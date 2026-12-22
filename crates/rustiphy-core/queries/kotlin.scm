[(line_comment) (block_comment)] @doc
(import) @import

(class_declaration "interface" name: (_) @name (class_body)? @body) @def.interface
((class_declaration (modifiers (class_modifier) @_m) name: (_) @name (enum_class_body)? @body) @def.enum
  (#eq? @_m "enum"))
(class_declaration name: (_) @name (class_body)? @body) @def.class
(object_declaration name: (_) @name (class_body)? @body) @def.class
(type_alias type: (_) @name) @def.type
(function_declaration (user_type) @owner . name: (_) @name (function_body)? @body) @def.function
(function_declaration name: (_) @name (function_body)? @body) @def.function
((property_declaration (modifiers (property_modifier) @_m) (variable_declaration . (identifier) @name)) @def.const
  (#eq? @_m "const"))

(delegation_specifier (constructor_invocation (user_type) @inherits))
(delegation_specifier (user_type) @implements)

(call_expression . (identifier) @callee) @call
(call_expression . (navigation_expression (_) @receiver (identifier) @callee .)) @call
