# frozen_string_literal: true

module Nmax
  # A declaration nmax refuses: the core's refusals, one per line, or a
  # registration rule's. Raised where the declaration is evaluated.
  class DeclarationError < StandardError; end

  # A red claim's failure in its generated example: its message is the
  # core's red text, the header, the reasons, then the block of runs.
  class Red < StandardError; end

  # Strict mode's refusal of a webmock stub installed outside a stand-in's
  # factory, with the core's text.
  class StrictModeError < StandardError; end
end
