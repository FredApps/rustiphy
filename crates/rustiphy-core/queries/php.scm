(comment) @doc
(namespace_use_declaration) @import
([(require_expression (string (string_content) @import))
  (require_once_expression (string (string_content) @import))
  (include_expression (string (string_content) @import))
  (include_once_expression (string (string_content) @import))]
  (#set! style "file"))

(class_declaration name: (_) @name body: (_) @body) @def.class
(interface_declaration name: (_) @name body: (_) @body) @def.interface
(trait_declaration name: (_) @name body: (_) @body) @def.trait
(enum_declaration name: (_) @name body: (_) @body) @def.enum
(function_definition name: (_) @name body: (_) @body) @def.function
(method_declaration name: (_) @name body: (_)? @body) @def.method
(const_declaration (const_element . (name) @name)) @def.const

(base_clause (_) @inherits)
(class_interface_clause (_) @implements)
(use_declaration [(name) (qualified_name)] @implements)

(function_call_expression function: [(name) (qualified_name)] @callee) @call
(member_call_expression object: (_) @receiver name: (name) @callee) @call
(nullsafe_member_call_expression object: (_) @receiver name: (name) @callee) @call
(scoped_call_expression scope: (_) @path name: (name) @callee) @call
(object_creation_expression [(name) (qualified_name)] @new)
