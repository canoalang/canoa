; The tags are those of tasks.json.
((source_file (fn_decl (modifier "export") name: (identifier) @run (#eq? @run "main")) @_main)
  (#set! tag canoa-main))

((test_decl "test" @run) @_test
  (#set! tag canoa-test))
