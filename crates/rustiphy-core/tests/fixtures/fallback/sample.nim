import std/strutils

type
  Point* = object
    x: int

proc add*(a, b: int): int =
  ## Doc
  result = a + b

proc main() =
  echo add(1, 2)
