# frozen_string_literal: true

module ConsumerSmoke
  # The checks in the consumer, each run with its environment alone (no
  # token). Ruby's warnings come first on a merged output, so a check reads
  # the last line where it reads one line.
  module Checks
    GUARD_OK = "nmax-real-guard: ok (1 real-tier example ran)\n"

    module_function

    def bundle_exec(vars, app, *cmd)
      ConsumerSmoke.run(vars, ConsumerSmoke.ruby_bin("bundle"), "exec", *cmd, chdir: app)
    end

    # A gem's executable through `ruby -S`: the stubs RubyGems writes into the
    # consumer's GEM_HOME/bin run "$bindir/ruby" (this Ruby is built
    # load-relative), and that bindir holds no ruby.
    def bundle_bin(vars, app, bin, *args)
      bundle_exec(vars, app, "ruby", "-S", bin, *args)
    end

    def load(vars, app, gemhome, version)
      loaded = bundle_exec(vars, app, "ruby", "-e",
                           'require "nmax"; print Nmax::Native.version[:version], " ", ' \
                           '$LOADED_FEATURES.grep(/nmax\.bundle\z/).join(",")')
      got, bundle = loaded.out.lines.last.to_s.split(" ", 2)
      unless loaded.status.success? && got == version && bundle.to_s.start_with?(gemhome)
        ConsumerSmoke.fail!("require \"nmax\" didn't load #{version}'s bundle from #{gemhome}", loaded)
      end
      ConsumerSmoke.ok("require \"nmax\" loads #{version}, its bundle " \
                       "#{bundle.delete_prefix(gemhome)} under the consumer's GEM_HOME")
    end

    def fast(vars, app)
      green = bundle_bin(vars, app, "rspec", "spec/geo_spec.rb")
      unless green.status.success? && green.out.include?("1 example, 0 failures")
        ConsumerSmoke.fail!("the green claim's nmax_fast didn't pass", green)
      end
      red = bundle_bin(vars, app, "rspec", "red/geo_red_spec.rb")
      unless red.status.exitstatus == 1 && red.out.include?("1 example, 1 failure") &&
             red.out.include?("Nmax::Red") && red.out.include?("known_address_red")
        ConsumerSmoke.fail!("the red twin's nmax_fast didn't fail with nmax's red text", red)
      end
      ConsumerSmoke.ok("a fast claim with a stand-in passes; its red twin fails with Nmax::Red")
    end

    def ratchet(vars, app)
      counted = bundle_bin(vars, app, "nmax-ratchet", "--", "spec")
      want = "nmax-ratchet: ok (0 assumptions)\n"
      unless counted.status.success? && counted.out.lines.last == want
        ConsumerSmoke.fail!("nmax-ratchet didn't print #{want.inspect}", counted)
      end
      ConsumerSmoke.ok("nmax-ratchet prints #{want.strip.inspect}")
    end

    # nmax-real-guard over the local server's claim; the server's log must show the request.
    def guard(vars, app, server)
      guarded = bundle_bin(vars.merge("SMOKE_URL" => server.url("/status")), app, "nmax-real-guard", "--",
                           "spec/local_real_spec.rb")
      hits = server.stop
      unless guarded.status.success? && guarded.out.end_with?(GUARD_OK) && hits.fetch("/status", 0) >= 1
        ConsumerSmoke.fail!("nmax-real-guard didn't pass the local server's claim (server hits: #{hits.inspect})",
                            guarded)
      end
      ConsumerSmoke.ok("nmax-real-guard passes a claim whose real tier asked the local server " \
                       "(#{hits['/status']} request)")
    end

    def source(vars, app)
      guarded = bundle_bin(vars, app, "nmax-real-guard", "--", "spec/source_spec.rb")
      unless guarded.status.success? && guarded.out.end_with?(GUARD_OK) &&
             guarded.out.include?("pub fn send(mut self, t: T)")
        ConsumerSmoke.fail!("nmax-real-guard didn't pass the source claim's real tier", guarded)
      end
      ConsumerSmoke.ok("nmax-real-guard passes a source claim's real tier, tokio's quotes fetched from GitHub")
    end
  end
end
