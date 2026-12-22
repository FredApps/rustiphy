const std = @import("std");
const ring = @import("util/ring.zig");

pub const max_items: usize = 32;

/// Doc.
/// More.
pub const Point = struct {
    x: i32,

    pub fn init(x: i32) Point {
        return .{ .x = x };
    }

    fn norm(self: Point) i32 {
        return helper(self.x);
    }
};

const Color = enum { red, green };

fn helper(a: i32) i32 {
    ring.push(a);
    unknown.go(a);
    return a;
}

pub fn main() void {
    _ = Point.init(3);
}
