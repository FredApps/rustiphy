(comment) @doc
(import_spec name: (package_identifier)? @alias path: (_) @import)

(type_spec name: (_) @name type: (struct_type) @body) @def.struct
(type_spec name: (_) @name type: (interface_type) @body) @def.interface
(type_spec name: (_) @name) @def.type
(type_alias name: (_) @name) @def.type
(method_elem name: (_) @name) @def.method
(source_file (const_declaration (const_spec name: (identifier) @name) @def.const))
(function_declaration name: (_) @name body: (_)? @body) @def.function
(method_declaration
  receiver: (parameter_list (parameter_declaration name: (identifier)? @self type: (_) @owner))
  name: (_) @name
  body: (_)? @body) @def.function

(field_declaration !name type: (type_identifier) @inherits)

(call_expression function: (identifier) @callee) @call
(call_expression function: (selector_expression operand: (_) @receiver field: (_) @callee)) @call
(composite_literal type: (type_identifier) @new)
(composite_literal type: (qualified_type package: (_) @receiver name: (_) @callee)) @call
