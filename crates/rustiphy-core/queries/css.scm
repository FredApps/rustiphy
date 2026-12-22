(comment) @doc
(import_statement (string_value (string_content) @import))
(import_statement (call_expression (arguments (string_value (string_content) @import))))

; Selectors are left out: they would outnumber every other symbol.
((rule_set (selectors) @_s (block (declaration (property_name) @name) @def.const))
  (#match? @_s ":root") (#match? @name "^--"))
(keyframes_statement (keyframes_name) @name) @def.const
