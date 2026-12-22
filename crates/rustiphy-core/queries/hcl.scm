(comment) @doc
((block . (identifier) @_k . (string_lit (template_literal) @name) . (string_lit (template_literal) @name) (body)? @body) @def.struct
  (#eq? @_k "resource"))
((block . (identifier) @_k . (string_lit (template_literal) @name) . (string_lit (template_literal) @name) (body)? @body) @def.struct
  (#eq? @_k "data") (#set! prefix "data"))
((block . (identifier) @_k . (string_lit (template_literal) @name) (body)? @body) @def.module
  (#eq? @_k "module") (#set! prefix "module"))
((block . (identifier) @_k . (string_lit (template_literal) @name) (body)? @body) @def.const
  (#eq? @_k "variable") (#set! prefix "var"))
((block . (identifier) @_k . (string_lit (template_literal) @name) (body)? @body) @def.const
  (#eq? @_k "output") (#set! prefix "output"))
((block . (identifier) @_k . (string_lit (template_literal) @name) (body)? @body) @def.const
  (#eq? @_k "provider") (#set! prefix "provider"))
((block . (identifier) @_k (body (attribute (identifier) @name) @def.const))
  (#eq? @_k "locals") (#set! prefix "local"))
