[(comment) (documentation_comment)] @doc
(using_directive) @import

(namespace_declaration name: (_) @name body: (_) @body) @def.module
(class_declaration name: (_) @name body: (_)? @body) @def.class
(record_declaration name: (_) @name body: (_)? @body) @def.class
(struct_declaration name: (_) @name body: (_)? @body) @def.struct
(interface_declaration name: (_) @name body: (_)? @body) @def.interface
(enum_declaration name: (_) @name body: (_)? @body) @def.enum
(delegate_declaration name: (_) @name) @def.type
(method_declaration name: (_) @name body: (_)? @body) @def.method
(constructor_declaration name: (_) @name body: (_)? @body) @def.method
(local_function_statement name: (_) @name body: (_)? @body) @def.function
((field_declaration (modifier) @_m (variable_declaration (variable_declarator name: (_) @name))) @def.const
  (#eq? @_m "const"))

((base_list (_) @implements) (#match? @implements "^I[A-Z]"))
((base_list (_) @inherits) (#not-match? @inherits "^I[A-Z]"))

(invocation_expression function: (identifier) @callee) @call
(invocation_expression function: (member_access_expression expression: _ @receiver name: (_) @callee)) @call
(object_creation_expression type: (_) @new)
