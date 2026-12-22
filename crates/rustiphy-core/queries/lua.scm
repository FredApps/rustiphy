(comment) @doc
((assignment_statement
  (variable_list . name: (identifier) @alias)
  (expression_list . value: (function_call name: (identifier) @_r arguments: (arguments (string content: (_) @import)))))
  (#eq? @_r "require"))
((function_call name: (identifier) @_r arguments: (arguments (string content: (_) @import)))
  (#eq? @_r "require"))

(function_declaration name: (_) @name body: (_)? @body) @def.function
(assignment_statement
  (variable_list . name: (_) @name)
  (expression_list . value: (function_definition body: (_)? @body))) @def.function
((chunk (variable_declaration (assignment_statement
  (variable_list . name: (identifier) @name)
  (expression_list . value: [(number) (string)]))) @def.const)
  (#match? @name "^[A-Z][A-Z0-9_]+$"))

(function_call name: (identifier) @callee) @call
(function_call name: (dot_index_expression table: (_) @receiver field: (_) @callee)) @call
(function_call name: (method_index_expression table: (_) @receiver method: (_) @callee)) @call
