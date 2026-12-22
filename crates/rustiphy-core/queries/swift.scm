[(comment) (multiline_comment)] @doc

(class_declaration "struct" name: (_) @name body: (_) @body) @def.struct
(class_declaration "enum" name: (_) @name body: (_) @body) @def.enum
(class_declaration "class" name: (_) @name body: (_) @body) @def.class
(class_declaration "actor" name: (_) @name body: (_) @body) @def.class
(class_declaration "extension" name: (_) @name) @scope
(protocol_declaration name: (_) @name body: (_) @body) @def.interface
(protocol_function_declaration name: (simple_identifier) @name) @def.method
(function_declaration name: (simple_identifier) @name body: (_) @body) @def.function
(init_declaration "init" @name body: (_)? @body) @def.method
(typealias_declaration name: (type_identifier) @name) @def.type
(source_file (property_declaration (value_binding_pattern "let") name: (pattern bound_identifier: (_) @name)) @def.const)

(inheritance_specifier inherits_from: (_) @inherits)

(call_expression . (simple_identifier) @callee) @call
(call_expression . (navigation_expression target: (_) @receiver suffix: (navigation_suffix suffix: (_) @callee))) @call
