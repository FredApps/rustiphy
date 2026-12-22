[(line_comment) (block_comment)] @doc
(import_declaration) @import

(class_declaration name: (_) @name body: (_) @body) @def.class
(record_declaration name: (_) @name body: (_) @body) @def.class
(interface_declaration name: (_) @name body: (_) @body) @def.interface
(annotation_type_declaration name: (_) @name body: (_) @body) @def.interface
(enum_declaration name: (_) @name body: (_) @body) @def.enum
(method_declaration name: (_) @name body: (_)? @body) @def.method
(constructor_declaration name: (_) @name body: (_) @body) @def.method
((field_declaration (modifiers) @_m declarator: (variable_declarator name: (_) @name)) @def.const
  (#match? @_m "static[^@]*final|final[^@]*static"))

(superclass (_) @inherits)
(super_interfaces (type_list (_) @implements))
(extends_interfaces (type_list (_) @inherits))

(method_invocation !object name: (_) @callee) @call
(method_invocation object: (_) @receiver name: (_) @callee) @call
(object_creation_expression type: (_) @new)
