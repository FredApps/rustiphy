require 'json'
require_relative 'lib/repo'

LIMIT = 3

module Acme
  # Doc.
  # More.
  class Service < Base
    include Runner
    MODE = 1

    def initialize(repo)
      @repo = repo
    end

    def run(x)
      helper(x)
      self.helper(x)
      @repo.save(x)
      Registry.add(x)
      puts x
    end

    def self.create
      Service.new(1)
    end

    private

    def helper(x)
      x
    end
  end

  class Registry
    def self.add(x)
      x
    end
  end
end

def top_level(x)
  Acme::Registry.add(x)
end
