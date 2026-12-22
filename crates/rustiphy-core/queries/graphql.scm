(comment) @doc
(object_type_definition (name) @name (fields_definition)? @body) @def.struct
(input_object_type_definition (name) @name (input_fields_definition)? @body) @def.struct
(interface_type_definition (name) @name (fields_definition)? @body) @def.interface
(enum_type_definition (name) @name (enum_values_definition)? @body) @def.enum
(union_type_definition (name) @name) @def.type
(scalar_type_definition (name) @name) @def.type
(directive_definition (name) @name) @def.macro
(operation_definition (name) @name (selection_set) @body) @def.function
(fragment_definition (fragment_name) @name (selection_set) @body) @def.function
(implements_interfaces (named_type) @implements)
