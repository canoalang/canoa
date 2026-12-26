(fn_decl) @function.around
(fn_decl body: (_ "{" (_)* @function.inside "}")) @function.around
(test_decl) @function.around
(test_decl body: (_ "{" (_)* @function.inside "}")) @function.around

[(type_decl) (enum_decl) (impl_decl)] @class.around
(type_decl (braces "{" (_)* @class.inside "}")) @class.around
(enum_decl body: (_ "{" (_)* @class.inside "}")) @class.around
(impl_decl body: (_ "{" (_)* @class.inside "}")) @class.around

(comment)+ @comment.around
