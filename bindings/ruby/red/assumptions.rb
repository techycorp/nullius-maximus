# frozen_string_literal: true

# The two assumptions red_spec.rb's claims and stand-ins depend on
# (crates/nmax-negative/src/assumptions.rs's), in a support file
# red_helper.rb requires.
module Toy
  QUOTA_ERROR = Nmax.assumption(:quota_error,
                                about: "toy:geocoder",
                                statement: "quota exhaustion returns OVER_QUERY_LIMIT",
                                context: "seen in the toy's logs on 2026-12-05\nno test or page states it")

  RETRY_AFTER = Nmax.assumption(:retry_after,
                                about: "toy:geocoder",
                                statement: "a 429 carries Retry-After in seconds",
                                context: "seen once in a manual run, 2026-12-05")
end
