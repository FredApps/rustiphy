(comment) @doc
((command name: (command_name (word) @_c) . argument: (_) @import) (#any-of? @_c "source" "."))

(function_definition name: (_) @name body: (_) @body) @def.function
(program (declaration_command (variable_assignment name: (variable_name) @name)) @def.const)

(command name: (command_name (word) @callee)) @call
