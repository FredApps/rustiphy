--!strict
local Players = game:GetService("Players")
local Signal = require(script.Parent.Signal)

export type Profile = {
	coins: number,
}

local MAX_COINS = 100

--[[ function hidden() end ]]
local Service = {}

function Service.new(): Profile
	local profile = { coins = 0 }
	if profile then
		profile.coins = clamp(5)
	end
	return profile
end

function Service:Destroy()
	print("function fake() end")
end

local function clamp(n: number): number
	return math.min(n, MAX_COINS)
end

return Service
