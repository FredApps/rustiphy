(comment) @doc
((variable_declaration . (identifier) @alias (builtin_function (builtin_identifier) @_b (arguments (string (string_content) @import))))
  (#eq? @_b "@import"))

(variable_declaration . (identifier) @name (struct_declaration) @body) @def.struct
(variable_declaration . (identifier) @name (union_declaration) @body) @def.struct
(variable_declaration . (identifier) @name (enum_declaration) @body) @def.enum
(source_file (variable_declaration "const" . (identifier) @name [(integer) (float) (string) (boolean) (binary_expression) (unary_expression)]) @def.const)
(function_declaration name: (_) @name body: (_)? @body) @def.function

(call_expression function: (identifier) @callee) @call
(call_expression function: (field_expression object: (_) @receiver member: (_) @callee)) @call
