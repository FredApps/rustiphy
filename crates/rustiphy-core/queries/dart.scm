[(comment) (documentation_comment)] @doc
(import_specification uri: (_) @import alias: (_)? @alias)

(class_declaration name: (_) @name body: (_)? @body) @def.class
(mixin_declaration name: (_) @name body: (_)? @body) @def.class
(enum_declaration name: (_) @name body: (_)? @body) @def.enum
(extension_declaration class: (_) @name) @scope
(type_alias . (type_identifier) @name) @def.type
(function_declaration signature: (function_signature name: (_) @name) body: (_)? @body) @def.function
(method_declaration signature: (method_signature (function_signature name: (_) @name)) body: (_)? @body) @def.method
(method_declaration signature: (method_signature (getter_signature name: (_) @name)) body: (_)? @body) @def.method
(method_declaration signature: (method_signature (setter_signature name: (_) @name)) body: (_)? @body) @def.method
(method_declaration signature: (method_signature (constructor_signature name: (_) @owner . name: (_) @name)) body: (_)? @body) @def.method
(method_declaration signature: (method_signature (constructor_signature name: (_) @name . parameters: (_))) body: (_)? @body) @def.method
(declaration (function_signature name: (_) @name)) @def.method
(declaration (constructor_signature name: (_) @owner . name: (_) @name)) @def.method
(declaration (constructor_signature name: (_) @name . parameters: (_))) @def.method
(top_level_variable_declaration (static_final_declaration_list (static_final_declaration name: (_) @name))) @def.const

(superclass type: (_) @inherits)
(mixins (type) @implements)
(interfaces (type) @implements)

(call_expression function: (identifier) @callee) @call
(call_expression function: (member_expression object: _ @receiver property: (_) @callee)) @call
