# frozen_string_literal: true

require_relative "../support/gvl_child"

# A source claim's real tier called on the main thread returns (RB9's
# finding): git's exit raises SIGCHLD, whose Ruby handler interrupts the main
# thread and so calls the call's unblocking function. A single retry loop
# around git and the fetches ran git again after each such interrupt and
# never ended (Ruby 3.3.5; with SIGCHLD at its system default it returned);
# git now runs once, outside the cancellable fetches (ext/nmax/src/source.rs).
# In a spawned child under a deadline (spec/support/gvl_child.rb).
RSpec.describe "source_real on the main thread" do
  it "returns its result though git's exit interrupts the thread" do
    expect(GvlChild.run("main_thread")).to eq("green" => true, "raised" => nil, "judged" => true,
                                              "hits" => { "/b" => 1 })
  end
end
