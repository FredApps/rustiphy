[(comment) (block_comment)] @doc
(import_declaration) @import

(class_definition name: (_) @name body: (_)? @body) @def.class
(object_definition name: (_) @name body: (_)? @body) @def.class
(trait_definition name: (_) @name body: (_)? @body) @def.trait
(enum_definition name: (_) @name body: (_)? @body) @def.enum
(type_definition name: (_) @name) @def.type
(function_definition name: (_) @name body: (_)? @body) @def.function
(function_declaration name: (_) @name) @def.function
((val_definition pattern: (identifier) @name) @def.const (#match? @name "^[A-Z]"))

(extends_clause [(type_identifier) (generic_type) (stable_type_identifier)] @inherits)

(call_expression function: (identifier) @callee) @call
(call_expression function: (field_expression value: (_) @receiver field: (_) @callee)) @call
(instance_expression (type_identifier) @new)
