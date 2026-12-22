(comment) @doc
(create_table (object_reference) @name (column_definitions)? @body) @def.struct
(create_view (object_reference) @name) @def.struct
(create_materialized_view (object_reference) @name) @def.struct
(create_type (object_reference) @name) @def.type
(create_function (object_reference) @name (function_body)? @body) @def.function
(create_index column: (identifier) @name) @def.const
(create_trigger . (keyword_create) (object_reference) @name) @def.const
