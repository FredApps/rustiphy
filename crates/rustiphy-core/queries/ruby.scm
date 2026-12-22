(comment) @doc
((call !receiver method: (identifier) @_m) @import (#any-of? @_m "require" "require_relative"))

(module name: (_) @name body: (_)? @body) @def.module
(class name: (_) @name body: (_)? @body) @def.class
(method name: (_) @name body: (_)? @body) @def.function
(singleton_method name: (_) @name body: (_)? @body) @def.function
(assignment left: (constant) @name) @def.const

(superclass (_) @inherits)

(call !receiver method: (identifier) @callee) @call
(call receiver: (_) @receiver method: (identifier) @callee) @call
((call receiver: [(constant) (scope_resolution)] @new method: (identifier) @_n) (#eq? @_n "new"))
