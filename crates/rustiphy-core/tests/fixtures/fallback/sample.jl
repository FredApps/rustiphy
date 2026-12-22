module Shapes

include("util.jl")

struct Circle
    r::Float64
end

function area(c::Circle)
    if c.r > 0
        return scale(c.r)
    end
    return 0.0
end

function scale(x)
    x * 2
end

end
