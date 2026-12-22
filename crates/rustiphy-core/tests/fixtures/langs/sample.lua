local ring = require("util.ring")
local json = require "json"

local M = {}
local MAX_ITEMS = 3

-- Doc.
-- More.
local function helper(a)
  return a
end

function M.run(a)
  helper(a)
  ring.push(a)
  unknown.go(a)
  print(a)
end

function M:method(a)
  self:other(a)
  M.run(a)
end

M.assigned = function(a) return helper(a) end

return M
