# frozen_string_literal: true

module Nmax
  # Strict mode's allowance (the archive's ruby-wrapper plan, "Strict
  # mode"): a fiber-local stack of grants, pushed while a stand-in's, an
  # own-code stand-in's or a subject's `unreachable` factory runs. A helper
  # the factory calls is inside it; a thread or fiber the factory starts
  # starts with an empty stack (Thread#[] is fiber-local), so its stubs are
  # outside. A grant is closed when its factory returns, so nothing that
  # kept a reference to it can use it later.
  module Allowance
    KEY = :__nmax_allowance
    Grant = Struct.new(:open)

    module_function

    # Runs the block with an open grant on top.
    def allowing(&)
      with(Grant.new(true), &)
    end

    # Runs the block with a closed grant on top: nothing in it is allowed,
    # even inside a factory (strict mode's own canary).
    def forbidding(&)
      with(Grant.new(false), &)
    end

    def allowed?
      stack = Thread.current[KEY]
      !stack.nil? && !stack.empty? && stack.last.open
    end

    def with(grant)
      stack = (Thread.current[KEY] ||= [])
      stack.push(grant)
      begin
        yield
      ensure
        grant.open = false
        stack.pop
      end
    end
  end
end
