(comment) @doc
(from_instruction as: (image_alias) @name) @def.module
(arg_instruction (arg_pair name: (_) @name)) @def.const
(from_instruction (image_spec name: (image_name) @local))
((copy_instruction (param) @local) (#match? @local "^--from="))
