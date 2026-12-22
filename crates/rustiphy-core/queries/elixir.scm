(comment) @doc
((call target: (identifier) @_k) @import (#any-of? @_k "alias" "import" "use" "require"))

((call target: (identifier) @_k (arguments . (alias) @name) (do_block) @body) @def.module
  (#any-of? @_k "defmodule" "defprotocol"))
((call target: (identifier) @_k (arguments . (alias) @name) (do_block)) @scope
  (#eq? @_k "defimpl"))
((call target: (identifier) @_k
  (arguments . [
    (identifier) @name
    (call target: (identifier) @name)
    (binary_operator left: (call target: (identifier) @name) operator: "when")])
  (do_block)? @body) @def.function
  (#any-of? @_k "def" "defp" "defdelegate" "defguard" "defguardp"))
((call target: (identifier) @_k
  (arguments . [
    (identifier) @name
    (call target: (identifier) @name)
    (binary_operator left: (call target: (identifier) @name) operator: "when")])
  (do_block)? @body) @def.macro
  (#any-of? @_k "defmacro" "defmacrop"))
((unary_operator operator: "@" operand: (call target: (identifier) @name (arguments [(integer) (float) (string) (atom) (list) (map)]))) @def.const
  (#not-any-of? @name "moduledoc" "doc" "typedoc" "behaviour" "impl" "derive" "tag" "spec" "type"))

(call target: (identifier) @callee) @call
(call target: (dot left: (alias) @path right: (identifier) @callee)) @call
