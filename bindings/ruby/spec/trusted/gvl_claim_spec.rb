# frozen_string_literal: true

require_relative "../support/gvl_child"

# Claim:    Ruby 3.3.5, a source claim's real-tier call made as the binding makes it (rb-sys's
#           `rb_thread_call_without_gvl2`, an unblocking function that sets a cancel flag, magnus's
#           `Ruby::thread_check_ints` after a cancelled or skipped call) lets the process's other threads run
#           while it waits on a fetch (RELEASED); `Thread#raise` on the calling thread while a fetch waits ends the
#           call with that exception once the fetch returns, and no later fetch is made (RAISES); after
#           `Thread#wakeup` there, the call returns its full result and fetches each URL once (WAKEUP); and with an
#           exception pending under `Thread.handle_interrupt(RuntimeError => :never)` the call returns its result,
#           the exception raised after the block (DEFERRED).
# Scope:    the test bundle's `NmaxTest::Native.source_real_local` (spec/support/test_bundle.rb), which runs the
#           shipped `source_real`'s two steps (ext/nmax/src/source.rs) with a local fetcher, against a spawned
#           local server (spec/support/raw_server.rb) that holds the first answer until released; each case in a
#           spawned child Ruby under a 20 s deadline (spec/support/gvl_child.rb), under nmax-fetch's 30 s read
#           timeout, so a fetch left waiting can't pass; rb-sys 0.9.126, magnus 0.8.2; darwin-arm64 (macOS 15), and
#           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), each stand-in's red below seen on each (Linux in CI
#           run 48912661476, 2026-12-12).
# Relied on by: `Nmax::Native.source_real` (writer's call 9): a source claim's fetches never stop the consumer's
#           other threads; a raising interrupt (`Timeout`, `Thread#raise`, a plain Ruby's Interrupt) ends the call
#           at the next fetch; one that raises nothing (`Thread#wakeup`, a signal's handler) doesn't.
# Fails if: the GVL is held through the call: no other thread runs, the child's main thread never sees the
#           request held nor writes the release, and the deadline ends the child (RELEASED: "no result");
#           `Thread#raise` doesn't stop the fetches, so the second one is made (RAISES' hits; stood in by the
#           cancel check ignored); `thread_check_ints` raises nothing for it, so Ruby skips the call again and
#           again on the pending interrupt (RAISES: "no result"; stood in by the loop without it);
#           `thread_check_ints` raises for a wakeup (WAKEUP's raised; stood in by a raise on every cancelled
#           attempt); a deferred exception is raised inside the block (DEFERRED's result; stood in by a check after
#           git that raises when `Thread.pending_interrupt?`).
#           Considered, not modelled: a deferred exception making Ruby skip the call (lesson 2's skipped call): the
#           raise-on-every-cancelled-attempt stand-in, which also raises on a skip, left DEFERRED green, so no skip
#           happens here and that world isn't reachable in this setup (the skip stays an inherited assumption);
#           `Thread#kill` and `Timeout` (they end the call through the same check, as outpunch's specs show for
#           its calls); a Fiber scheduler (out of scope).
# Control:  WAKEUP is RAISES' setup with the interrupt that may not end the call: the same two URLs and held
#           answer give the full result and both fetches; RAISES' hits assert the first fetch was made.
RSpec.describe "source_real with the GVL released" do
  it "lets other threads run while it waits on a fetch (RELEASED)" do
    expect(GvlChild.run("released")).to eq("ticked" => 3, "green" => true, "hits" => { "/a" => 1 })
  end

  it "ends with Thread#raise's exception once the fetch in flight returns, fetching nothing more (RAISES)" do
    expect(GvlChild.run("raise")).to eq("green" => nil, "raised" => "stop", "judged" => false,
                                        "hits" => { "/a" => 1 })
  end

  it "returns the full result after Thread#wakeup, each URL fetched once (WAKEUP)" do
    expect(GvlChild.run("wakeup")).to eq("green" => true, "raised" => nil, "judged" => true,
                                         "hits" => { "/a" => 1, "/b" => 1 })
  end

  it "returns its result under a deferred interrupt, which is raised after the block (DEFERRED)" do
    expect(GvlChild.run("deferred")).to eq("green" => true, "raised" => "deferred", "judged" => true,
                                           "hits" => { "/b" => 1 })
  end
end
