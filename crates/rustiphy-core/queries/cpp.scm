(comment) @doc
(preproc_include path: (string_literal) @import)

(struct_specifier name: (_) @name body: (_) @body) @def.struct
(union_specifier name: (_) @name body: (_) @body) @def.struct
(enum_specifier name: (_) @name body: (_) @body) @def.enum
(type_definition type: (struct_specifier !name body: (_) @body) declarator: (type_identifier) @name) @def.struct
(type_definition type: (union_specifier !name body: (_) @body) declarator: (type_identifier) @name) @def.struct
(type_definition type: (enum_specifier !name body: (_) @body) declarator: (type_identifier) @name) @def.enum
(type_definition type: [(primitive_type) (sized_type_specifier) (type_identifier)] declarator: (type_identifier) @name) @def.type

; A define without a value is an include guard or a flag.
(preproc_def name: (_) @name value: (_)) @def.const
(preproc_function_def name: (_) @name value: (_) @body) @def.macro

; Prototypes are left out: the definition is the symbol callers mean.
(function_definition declarator: (function_declarator declarator: (_) @name) body: (_) @body) @def.function
(function_definition declarator: (pointer_declarator declarator: (function_declarator declarator: (_) @name)) body: (_) @body) @def.function
(function_definition declarator: (pointer_declarator declarator: (pointer_declarator declarator: (function_declarator declarator: (_) @name))) body: (_) @body) @def.function

(call_expression function: (identifier) @callee) @call

(class_specifier name: (_) @name body: (_) @body) @def.class
(namespace_definition name: (_) @name body: (_) @body) @def.module
(alias_declaration name: (_) @name) @def.type
(concept_definition name: (_) @name) @def.trait
(function_definition declarator: (reference_declarator (function_declarator declarator: (_) @name)) body: (_) @body) @def.function

(base_class_clause [(type_identifier) (qualified_identifier) (template_type)] @inherits)

(call_expression function: (field_expression argument: (_) @receiver field: (field_identifier) @callee)) @call
(call_expression function: (qualified_identifier) @callee) @call
(call_expression function: (template_function name: (identifier) @callee)) @call
(new_expression type: [(type_identifier) (qualified_identifier) (template_type)] @new)
