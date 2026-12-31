//! The human-readable IR of section 5, restricted to the M1 node set.

use crate::*;

pub fn dump(ir: &FileIr) -> String {
    let mut out = String::new();
    for item in &ir.reexports {
        let (word, mark) = match item.kind {
            ReExportKind::Type => ("type ", " #type-only"),
            _ => ("", ""),
        };
        let name = name(&item.name);
        out.push_str(&format!(
            "export {word}{{ {name} }} from {}{mark}\n",
            item.module
        ));
    }
    for (i, item) in ir.items.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if let Some(cond) = &item.cfg {
            out.push_str(&format!("native_if {cond}\n"));
        }
        if let ItemKind::Type(id) = &item.kind {
            let declaration = &ir.decls[*id];
            if let DeclKind::Enum { variants, .. } = &declaration.kind {
                out.push_str(&format!(
                    "{}enum {} {{ {} }}\n",
                    vis(declaration.vis),
                    name(&declaration.name),
                    variants
                        .iter()
                        .map(|variant| name(&variant.name))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                continue;
            }
            if let DeclKind::Foreign { entries } = &declaration.kind {
                out.push_str(&format!(
                    "{}extern type {} {{",
                    vis(declaration.vis),
                    name(&declaration.name)
                ));
                for entry in entries {
                    out.push_str(&format!(" {}`{}`", entry.target.word(), entry.text.text));
                }
                out.push_str(" }\n");
                continue;
            }
            let DeclKind::Record { fields } = &declaration.kind else {
                unreachable!()
            };
            out.push_str(&format!(
                "{}type {} = {{\n",
                vis(declaration.vis),
                name(&declaration.name)
            ));
            for field in fields {
                out.push_str(&format!(
                    "  {}: {}{}{},\n",
                    name(&field.name),
                    ty(ir, field.ty),
                    flag(field.indirect, "indirect"),
                    flag(field.default.is_some(), "default")
                ));
            }
            out.push_str("}\n");
            continue;
        }
        let locals = match &item.kind {
            ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => &f.locals,
            ItemKind::State(s) => &s.locals,
            ItemKind::Type(_) => unreachable!("declarations have no locals"),
            ItemKind::Main(_) => {
                let ItemKind::Main(main) = &item.kind else {
                    unreachable!()
                };
                out.push_str(&format!(
                    "main cn_main -> {}{}{}{}\n",
                    item_name(ir, ItemRef::Own(main.main)),
                    flag(main.takes_args, "args"),
                    flag(main.returns_int, "int"),
                    flag(main.is_async, "async")
                ));
                continue;
            }
        };
        let labels = match &item.kind {
            ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => Some(&f.labels),
            _ => None,
        };
        let d = Dump { ir, locals, labels };
        match &item.kind {
            ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => {
                out.push_str(vis(f.vis));
                out.push_str(if f.native.is_some() {
                    "extern fn "
                } else {
                    "fn "
                });
                out.push_str(&name(&f.name));
                out.push('(');
                out.push_str(
                    &f.params
                        .iter()
                        .map(|p| {
                            format!(
                                "{} {}",
                                match p.mode {
                                    ParamMode::Read => "read",
                                    ParamMode::Owned => "owned",
                                    ParamMode::Mut => "mut",
                                },
                                d.local(p.local)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                out.push_str(&format!(
                    "): {}{}{}{} {{\n",
                    ty(ir, f.result),
                    flag(f.is_async, "async"),
                    flag(f.isolation == Isolation::MainActor, "MainActor"),
                    flag(f.kotlin_inline, "inline")
                ));
                for target in canoa_base::Target::ALL {
                    if let Some(raw) = f.inline_text(target) {
                        out.push_str(&format!("  inline {} {:?}\n", target.word(), raw.text));
                    }
                }
                if !f.entry.is_empty() {
                    out.push_str("  entry\n");
                    d.block(&f.entry.checks, 2, &mut out);
                }
                d.block(&f.body, 1, &mut out);
                out.push_str("}\n");
            }
            ItemKind::State(s) => {
                out.push_str(&format!(
                    "{}state {} {}: {} = ",
                    vis(s.vis),
                    if s.is_let { "let" } else { "const" },
                    name(&s.name),
                    ty(ir, s.ty)
                ));
                match &s.init {
                    StateInit::Constant(e) => {
                        out.push_str(&d.expr(e, 0));
                        out.push('\n');
                    }
                    StateInit::Lazy(b) => {
                        out.push_str("lazy {\n");
                        d.block(b, 1, &mut out);
                        out.push_str("}\n");
                    }
                }
            }
            ItemKind::Main(_) | ItemKind::Type(_) => unreachable!(),
        }
    }
    out
}

fn flag(on: bool, text: &str) -> String {
    if on {
        format!(" #{text}")
    } else {
        String::new()
    }
}
fn vis(v: Vis) -> &'static str {
    match v {
        Vis::Private => "",
        Vis::Export => "export ",
        Vis::Public => "public ",
    }
}
pub(crate) fn name(n: &Name) -> String {
    match n {
        Name::User(s) => s.to_string(),
        Name::Label(n) => format!("cn_l{n}"),
        Name::Made(name) => name.canonical(),
        Name::Temp { prefix, n } => format!(
            "cn_{}{n}",
            match prefix {
                TempPrefix::T => "t",
                TempPrefix::B => "b",
                TempPrefix::S => "s",
                TempPrefix::I => "i",
                TempPrefix::W => "w",
                TempPrefix::E => "e",
            }
        ),
    }
}
fn ty(ir: &FileIr, id: TypeId) -> String {
    match ir.types[id] {
        Type::Param(index) => return format!("param{index}"),
        Type::Void => "void",
        Type::Never => "never",
        Type::Bool => "bool",
        Type::Int => "int",
        Type::Float => "float",
        Type::Fixed(fixed) => fixed.name(),
        Type::String => "string",
        Type::Char => "char",
        Type::Bytes => "Bytes",
        Type::TextWriter => "TextWriter",
        Type::Range => "Range",
        Type::Foreign => "foreign",
        Type::Optional(inner) => return format!("{}?", ty(ir, inner)),
        Type::Array(element) => return format!("{}[]", ty(ir, element)),
        Type::Map(key, value) => return format!("Map<{}, {}>", ty(ir, key), ty(ir, value)),
        Type::Set(element) => return format!("Set<{}>", ty(ir, element)),
        Type::Tuple(ref parts) => {
            return format!(
                "[{}]",
                parts
                    .iter()
                    .map(|part| ty(ir, *part))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Type::Named { decl, .. } => return name(&ir.decls[decl].name),
        Type::Cell(inner) => return format!("cell {}", ty(ir, inner)),
        Type::Fn {
            ref params,
            result,
            is_async,
        } => {
            return format!(
                "{}({}) => {}",
                if is_async { "async " } else { "" },
                params
                    .iter()
                    .map(|param| ty(ir, *param))
                    .collect::<Vec<_>>()
                    .join(", "),
                ty(ir, result)
            );
        }
        Type::Shape { ref args, shape } => {
            return format!(
                "{{ {} }}",
                ir.shapes[shape]
                    .fields
                    .iter()
                    .zip(args)
                    .map(|(field, field_ty)| format!("{}: {}", name(field), ty(ir, *field_ty)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    .into()
}
fn item_name(ir: &FileIr, r: ItemRef) -> String {
    match r {
        ItemRef::Own(i) => match &ir.items[i.0 as usize].kind {
            ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => name(&f.name),
            ItemKind::State(s) => name(&s.name),
            ItemKind::Type(id) => name(&ir.decls[*id].name),
            ItemKind::Main(_) => "cn_main".into(),
        },
        ItemRef::Other(i) => {
            let other = &ir.others[i];
            format!(
                "{}::{}",
                other.module,
                match &other.kind {
                    OtherKind::Fn(f) | OtherKind::Derived(Derived { func: f, .. }) => name(&f.name),
                    OtherKind::State { name: n, .. } => name(n),
                }
            )
        }
    }
}
fn reason(r: CopyReason) -> &'static str {
    match r {
        CopyReason::Unproved => "unproved",
        CopyReason::UsedLater => "used-later",
        CopyReason::CannotMove => "cannot-move",
        CopyReason::ChangesWhileViewed => "changes-while-viewed",
        CopyReason::ParamStored => "param-stored",
        CopyReason::SharedAcrossCall => "shared-across-call",
        CopyReason::CopyInOut => "copy-in-out",
        CopyReason::Capture => "capture",
        CopyReason::FrozenCapture => "frozen-capture",
        CopyReason::SwiftPayload => "swift-payload",
        CopyReason::Boundary => "boundary",
    }
}
fn bin(op: BinOp) -> (&'static str, u8) {
    match op {
        BinOp::Add => ("+", 7),
        BinOp::Sub => ("-", 7),
        BinOp::Mul => ("*", 8),
        BinOp::Div => ("/", 8),
        BinOp::Rem => ("%", 8),
        BinOp::Pow => ("**", 9),
        BinOp::Eq => ("==", 5),
        BinOp::Ne => ("!=", 5),
        BinOp::Lt => ("<", 6),
        BinOp::Le => ("<=", 6),
        BinOp::Gt => (">", 6),
        BinOp::Ge => (">=", 6),
        BinOp::BitAnd => ("&", 8),
        BinOp::BitOr => ("|", 7),
        BinOp::BitXor => ("^", 7),
        BinOp::Shl => ("<<", 8),
        BinOp::Shr => (">>", 8),
    }
}
struct Dump<'a> {
    ir: &'a FileIr,
    locals: &'a canoa_base::IdVec<LocalId, Local>,
    labels: Option<&'a canoa_base::IdVec<LabelId, Name>>,
}
impl Dump<'_> {
    fn label(&self, id: LabelId) -> String {
        name(&self.labels.expect("labels belong to a function")[id])
    }
    fn local(&self, id: LocalId) -> String {
        let l = &self.locals[id];
        format!(
            "{}: {}{}{}{}{}{}{}{}",
            name(&l.name),
            ty(self.ir, l.ty),
            flag(l.repr == LocalRepr::Builder, "builder"),
            flag(l.repr == LocalRepr::View, "view"),
            flag(l.repr == LocalRepr::Parts, "parts"),
            flag(l.repr == LocalRepr::Copied, "copied"),
            flag(matches!(l.repr, LocalRepr::Position(_)), "position"),
            flag(l.unused, "unused"),
            match l.counter {
                None => "",
                Some(CounterMark::Counter32) => " #counter32",
                Some(CounterMark::Counter64) => " #counter64",
            }
        )
    }
    fn place(&self, p: &Place) -> String {
        let mut text = match p.root {
            Root::Local(l) => name(&self.locals[l].name),
            Root::State(i) => item_name(self.ir, i),
        };
        if p.steps.is_empty() {
            return text;
        }
        let mut ty = match p.root {
            Root::Local(local) => self.locals[local].ty,
            Root::State(ItemRef::Own(id)) => match &self.ir.items[id.0 as usize].kind {
                ItemKind::State(state) => state.ty,
                _ => unreachable!(),
            },
            Root::State(ItemRef::Other(id)) => match self.ir.others[id].kind {
                OtherKind::State { ty, .. } => ty,
                _ => unreachable!(),
            },
        };
        for step in &p.steps {
            match step {
                Step::Field(index) => {
                    let field = self
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&name(field.name));
                    ty = field.ty;
                }
                Step::Payload { variant, field } => {
                    let declaration =
                        &self.ir.enum_variants(ty).expect("payload enum")[*variant as usize];
                    text.push_str(&format!(
                        ".{}.{}",
                        name(&declaration.name),
                        name(&declaration.fields[*field as usize].name)
                    ));
                    ty = declaration.fields[*field as usize].ty;
                }
                Step::Elem(index) => {
                    text.push_str(&format!("[{index}]"));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                Step::Index { index, check } => {
                    text.push_str(&format!(
                        "[{}]{}",
                        self.expr(index, 0),
                        flag(check.elem_may_be_null, "nullable-element")
                            + &flag(check.passed, "passed")
                    ));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                Step::Entry { key } => {
                    text.push_str(&format!(".get({})!", self.expr(key, 0)));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                Step::Unwrap { proved } => {
                    text.push('!');
                    text.push_str(&flag(*proved, "proved"));
                    let Type::Optional(inner) = self.ir.types[ty] else {
                        unreachable!()
                    };
                    ty = inner;
                }
                Step::Cell => ty = self.ir.projected_type(ty, std::slice::from_ref(step)),
            }
        }
        text
    }
    fn scratch(&self, s: Scratch) -> String {
        let roles = [
            ("t", s.t),
            ("p", s.p),
            ("x", s.x),
            ("y", s.y),
            ("s", s.s),
            ("i", s.i),
        ]
        .into_iter()
        .filter_map(|(r, l)| {
            l.get()
                .map(|l| format!("{r}: {}", name(&self.locals[l].name)))
        })
        .collect::<Vec<_>>();
        if roles.is_empty() {
            String::new()
        } else {
            format!(" #scratch({})", roles.join(", "))
        }
    }
    fn marks(&self, m: OpMark, s: Scratch, checked: bool) -> String {
        format!(
            "{}{}{}{}{}",
            if checked && m.proof != Proof::Checked {
                format!(" #{:?}", m.proof)
            } else {
                String::new()
            },
            flag(m.zero_test, "zero-test"),
            flag(m.non_negative, "non-negative"),
            flag(m.in_index, "in-index"),
            self.scratch(s)
        )
    }
    fn pattern(&self, pattern: &Pattern, subject: TypeId) -> String {
        let base = match self.ir.types[subject] {
            Type::Optional(inner) => inner,
            _ => subject,
        };
        match pattern {
            Pattern::Wild => "_".into(),
            Pattern::Null => "null".into(),
            Pattern::Bind { local, mark } => format!(
                "{}{}",
                match mark {
                    BindMark::View => "view ".into(),
                    BindMark::Moved => "move ".into(),
                    BindMark::Copied(r) => format!("copy({}) ", reason(*r)),
                },
                name(&self.locals[*local].name)
            ),
            Pattern::Lit(literal) => self.expr(
                &Expr {
                    kind: ExprKind::Lit(literal.clone()),
                    ty: base,
                    origin: Origin::Made(canoa_base::Span::default()),
                },
                0,
            ),
            Pattern::Variant { variant, payload } => {
                let variant =
                    &self.ir.enum_variants(base).expect("enum pattern")[*variant as usize];
                let fields = payload
                    .as_ref()
                    .map(|parts| {
                        format!(
                            "({})",
                            parts
                                .iter()
                                .zip(&variant.fields)
                                .map(|(part, field)| self.pattern(part, field.ty))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    })
                    .unwrap_or_default();
                format!(".{}{fields}", name(&variant.name))
            }
            Pattern::Tuple(parts) => {
                let Type::Tuple(types) = &self.ir.types[base] else {
                    unreachable!("tuple pattern")
                };
                format!(
                    "[{}]",
                    parts
                        .iter()
                        .zip(types)
                        .map(|(part, ty)| self.pattern(part, *ty))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
            Pattern::Record(fields) => format!(
                "{{ {} }}",
                fields
                    .iter()
                    .map(|(index, part)| {
                        let field = self
                            .ir
                            .record_field(base, *index as usize)
                            .expect("record pattern");
                        format!("{}: {}", name(field.name), self.pattern(part, field.ty))
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.pattern(part, subject))
                .collect::<Vec<_>>()
                .join(" | "),
        }
    }
    fn expr(&self, e: &Expr, parent: u8) -> String {
        let (text, prec) = match &e.kind {
            ExprKind::Try(operand) => (format!("try {}", self.expr(operand, 13)), 13),
            ExprKind::ToCanoa(operand) => (
                format!("to_canoa<{}>({})", ty(self.ir, e.ty), self.expr(operand, 0)),
                12,
            ),
            ExprKind::Foreign(op) => {
                let text: String = (op.pieces().into_iter())
                    .map(|piece| match piece {
                        ForeignPiece::Text(text) => text,
                        ForeignPiece::Assertion(name) => format!(" as {name}"),
                        ForeignPiece::TypeArgs([]) => String::new(),
                        ForeignPiece::TypeArgs(args) => {
                            let args: Vec<_> = args.iter().map(|arg| ty(self.ir, *arg)).collect();
                            format!("<{}>", args.join(", "))
                        }
                        ForeignPiece::TrapNull => "cn_trapNull".into(),
                        ForeignPiece::Operand(operand) => self.expr(operand, 0),
                    })
                    .collect();
                (format!("foreign({text})"), 12)
            }
            ExprKind::Await(operand) => (format!("await {}", self.expr(operand, 13)), 13),
            ExprKind::Spawn(operand) => (format!("spawn {}", self.expr(operand, 13)), 13),
            ExprKind::FnRef(item, captures) => {
                let mut text = format!("fn {}", item_name(self.ir, *item));
                if !captures.is_empty() {
                    let captures: Vec<_> =
                        captures.iter().map(|value| self.expr(value, 0)).collect();
                    text.push_str(&format!(" captures({})", captures.join(", ")));
                }
                (text, 14)
            }
            ExprKind::Match {
                subject,
                arms,
                consumed,
            } => {
                let mut text = format!(
                    "match {}{} {{\n",
                    self.expr(subject, 0),
                    flag(*consumed, "consumed")
                );
                for arm in arms {
                    text.push_str(&format!(
                        "  {}{} => ",
                        self.pattern(&arm.pattern, subject.ty),
                        arm.guard
                            .as_ref()
                            .map(|guard| format!(" if {}", self.expr_at(guard, 0, 1)))
                            .unwrap_or_default()
                    ));
                    match &arm.value {
                        ArmValue::Expr(value) => text.push_str(&self.expr_at(value, 0, 1)),
                        ArmValue::Leave(body) => {
                            text.push_str("{\n");
                            self.block(body, 2, &mut text);
                            text.push_str("  }");
                        }
                    }
                    text.push('\n');
                }
                text.push('}');
                (text, 0)
            }
            ExprKind::Lit(l) => (
                match l {
                    Lit::Null => "null".into(),
                    Lit::Bool(v) => v.to_string(),
                    Lit::Int(v) => v.to_string(),
                    Lit::Float(v) => {
                        let mut t = float_literal(*v);
                        if v.is_finite() && !t.contains(['.', 'e']) {
                            t.push_str(".0")
                        }
                        t
                    }
                    Lit::Str(s) => format!("{s:?}"),
                    Lit::Char(value) => format!("{value:?}"),
                },
                12,
            ),
            ExprKind::Coalesce(left, right) => (
                format!("{} ?? {}", self.expr(left, 2), self.expr(right, 1)),
                1,
            ),
            ExprKind::Exit(exit) => (
                match exit {
                    Exit::Return(Some(value)) => format!("return {}", self.expr(value, 0)),
                    Exit::Return(None) => "return".into(),
                    Exit::Break(label) => label.map_or("break".into(), |label| {
                        format!("break {}", self.label(label))
                    }),
                    Exit::Continue(label) => label.map_or("continue".into(), |label| {
                        format!("continue {}", self.label(label))
                    }),
                },
                0,
            ),
            ExprKind::Is { operand, variant } => {
                let variant =
                    &self.ir.enum_variants(operand.ty).expect("enum test")[*variant as usize];
                (
                    format!("{} is .{}", self.expr(operand, 7), name(&variant.name)),
                    7,
                )
            }
            ExprKind::Unwrap { operand, proved } => (
                format!("{}!{}", self.expr(operand, 11), flag(*proved, "proved")),
                11,
            ),
            ExprKind::Use { place, how } => (
                format!(
                    "{}{}",
                    match how {
                        Use::Read | Use::Store(StoreMark::Plain) => String::new(),
                        Use::Store(StoreMark::Move) => "move ".into(),
                        Use::Store(StoreMark::Alias) => "alias ".into(),
                        Use::Store(StoreMark::Share) => "share ".into(),
                        Use::Store(StoreMark::Copy(r)) => format!("copy({}) ", reason(*r)),
                    },
                    self.place(place)
                ),
                12,
            ),
            ExprKind::Call(c) => {
                let callee = match c.callee {
                    Callee::Hidden { kind, param } => format!("hidden{param}.{kind:?}"),
                    Callee::Local(local) => format!("local{}", local.0),
                    Callee::Fn(i) => item_name(self.ir, i),
                    Callee::Intrinsic(i) => format!("@{}", info(i).key),
                };
                let args = c
                    .args
                    .iter()
                    .map(|arg| match arg {
                        Arg::Value(value) => self.expr(value, 0),
                        Arg::Mut(place, pass) => format!(
                            "&{}{}",
                            self.place(place),
                            flag(*pass == MutPass::CopyInOut, "copy-in-out")
                        ),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let type_args = if c.type_args.is_empty() {
                    String::new()
                } else {
                    format!(
                        "<{}>",
                        c.type_args
                            .iter()
                            .map(|&t| ty(self.ir, t))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                fn hidden(ir: &FileIr, argument: &HiddenArg) -> String {
                    let HiddenKind::Derived(kind) = argument.kind;
                    let name = match kind {
                        DerivedKind::Copy => "copy",
                        DerivedKind::Eq => "eq",
                        DerivedKind::Cmp => "cmp",
                        DerivedKind::Show => "show",
                        DerivedKind::Inner => "inner",
                    };
                    let item = argument
                        .item
                        .map(|item| item_name(ir, item))
                        .unwrap_or_else(|| "builtin".into());
                    let nested = argument
                        .hidden
                        .iter()
                        .map(|arg| hidden(ir, arg))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{name}<{}>={item}({nested})", ty(ir, argument.of))
                }
                let hidden = if c.hidden.is_empty() {
                    String::new()
                } else {
                    format!(
                        " hidden[{}]",
                        c.hidden
                            .iter()
                            .map(|arg| hidden(self.ir, arg))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                (
                    format!(
                        "{callee}{type_args}({args}){hidden}{}{}",
                        flag(c.fit_test, "fit"),
                        self.marks(
                            c.mark,
                            c.scratch,
                            matches!(
                                c.callee,
                                Callee::Intrinsic(Intrinsic::IntDiv | Intrinsic::IntConstruct)
                            )
                        )
                    ),
                    11,
                )
            }
            ExprKind::Array(parts) => (
                format!(
                    "[{}]",
                    parts
                        .iter()
                        .map(|part| match part {
                            ArrayPart::Elem(value) => self.expr(value, 0),
                            ArrayPart::Spread(value) => format!("...{}", self.expr(value, 0)),
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                12,
            ),
            ExprKind::Tuple(parts) => (
                format!(
                    "[{}]",
                    parts
                        .iter()
                        .map(|part| self.expr(part, 0))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                12,
            ),
            ExprKind::Variant {
                ty: enum_ty,
                variant,
                payload,
            } => {
                let name = name(
                    &self.ir.enum_variants(*enum_ty).expect("enum variant")[*variant as usize].name,
                );
                (
                    if payload.is_empty() {
                        format!("{}.{name}", ty(self.ir, *enum_ty))
                    } else {
                        format!(
                            "{}.{name}({})",
                            ty(self.ir, *enum_ty),
                            payload
                                .iter()
                                .map(|value| self.expr(value, 0))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    },
                    12,
                )
            }
            ExprKind::Record { ty: record, fields } => {
                let declarations = self.ir.record_fields(*record).expect("record constructor");
                let fields = fields
                    .iter()
                    .map(|field| {
                        format!(
                            "{}: {}{}",
                            name(declarations[field.field as usize].name),
                            self.expr(&field.value, 0),
                            match field.from {
                                FieldFrom::Written => "",
                                FieldFrom::Default => " #default",
                                FieldFrom::Absent => " #absent",
                                FieldFrom::Spread => " #spread",
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                (format!("{} {{ {fields} }}", ty(self.ir, *record)), 12)
            }
            ExprKind::Unary {
                op,
                operand,
                mark,
                scratch,
            } => (
                format!(
                    "{}{}{}",
                    match op {
                        UnOp::Neg => "-",
                        UnOp::Not => "!",
                        UnOp::BitNot => "~",
                    },
                    self.expr(operand, 10),
                    self.marks(
                        *mark,
                        *scratch,
                        *op == UnOp::Neg && self.ir.types[e.ty] == Type::Int
                    )
                ),
                10,
            ),
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark,
                scratch,
            } => {
                let (op_text, p) = bin(*op);
                (
                    format!(
                        "{} {op_text} {}{}",
                        self.expr(lhs, if *op == BinOp::Pow { p + 1 } else { p }),
                        self.expr(rhs, if *op == BinOp::Pow { p } else { p + 1 }),
                        self.marks(
                            *mark,
                            *scratch,
                            self.ir.types[lhs.ty] == Type::Int
                                && matches!(
                                    op,
                                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem | BinOp::Pow
                                )
                        )
                    ),
                    p,
                )
            }
            ExprKind::And(a, b) => (format!("{} && {}", self.expr(a, 4), self.expr(b, 5)), 4),
            ExprKind::Or(a, b) => (format!("{} || {}", self.expr(a, 3), self.expr(b, 4)), 3),
            ExprKind::Cond { cond, then, els } => (
                format!(
                    "{} ? {} : {}",
                    self.expr(cond, 3),
                    self.expr(then, 0),
                    self.expr(els, 2)
                ),
                2,
            ),
            ExprKind::Template(t) => {
                let mut out = "`".to_string();
                for part in &t.parts {
                    match part {
                        TemplatePart::Text(s) => out.push_str(
                            &s.replace('\\', "\\\\")
                                .replace('`', "\\`")
                                .replace("${", "\\${"),
                        ),
                        TemplatePart::Hole(e) => out.push_str(&format!("${{{}}}", self.expr(e, 0))),
                    }
                }
                out.push('`');
                out.push_str(&self.scratch(t.scratch));
                (out, 12)
            }
        };
        if prec < parent {
            format!("({text})")
        } else {
            text
        }
    }
    fn expr_at(&self, value: &Expr, parent: u8, depth: usize) -> String {
        self.expr(value, parent)
            .replace('\n', &format!("\n{}", "  ".repeat(depth)))
    }
    fn block(&self, b: &Block, depth: usize, out: &mut String) {
        for st in &b.stmts {
            out.push_str(&"  ".repeat(depth));
            match &st.kind {
                StmtKind::Let { local, init } => {
                    out.push_str(if init.is_none() || self.locals[*local].changed {
                        "let "
                    } else {
                        "const "
                    });
                    out.push_str(&self.local(*local));
                    if let Some(e) = init {
                        out.push_str(" = ");
                        out.push_str(&self.expr_at(e, 0, depth));
                    }
                }
                StmtKind::Assign {
                    place,
                    op,
                    value,
                    mark,
                    scratch,
                } => out.push_str(&format!(
                    "{} {}= {}{}",
                    self.place(place),
                    match op {
                        None => "",
                        Some(AssignOp::Add) => "+",
                        Some(AssignOp::Sub) => "-",
                        Some(AssignOp::Mul) => "*",
                        Some(AssignOp::Div) => "/",
                        Some(AssignOp::Rem) => "%",
                    },
                    self.expr_at(value, 0, depth),
                    self.marks(*mark, *scratch, op.is_some())
                )),
                StmtKind::Expr(e) => out.push_str(&self.expr_at(e, 0, depth)),
                StmtKind::Drop(e) => out.push_str(&format!("_ = {}", self.expr_at(e, 0, depth))),
                StmtKind::Match {
                    subject,
                    arms,
                    consumed,
                } => {
                    out.push_str(&format!(
                        "match {}{} {{\n",
                        self.expr_at(subject, 0, depth),
                        flag(*consumed, "consumed")
                    ));
                    for arm in arms {
                        out.push_str(&format!(
                            "{}{}{} => {{\n",
                            "  ".repeat(depth + 1),
                            self.pattern(&arm.pattern, subject.ty),
                            arm.guard
                                .as_ref()
                                .map(|guard| format!(" if {}", self.expr_at(guard, 0, depth + 1)))
                                .unwrap_or_default()
                        ));
                        self.block(&arm.body, depth + 2, out);
                        out.push_str(&format!("{}}}\n", "  ".repeat(depth + 1)));
                    }
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::Labeled { label, body } => {
                    out.push_str(&format!("{}: {{\n", self.label(*label)));
                    self.block(body, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::Scope(b) => {
                    out.push_str("scope {\n");
                    self.block(b, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::If { cond, then, els } => {
                    out.push_str(&format!("if {} {{\n", self.expr_at(cond, 0, depth)));
                    self.block(then, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                    if !els.stmts.is_empty() {
                        out.push_str(" else {\n");
                        self.block(els, depth + 1, out);
                        out.push_str(&format!("{}}}", "  ".repeat(depth)));
                    }
                }
                StmtKind::NativeIf { cond, then, els } => {
                    out.push_str(&format!(
                        "native_if {cond} {{
"
                    ));
                    self.block(then, depth + 1, out);
                    out.push_str(&format!(
                        "{}}} else {{
",
                        "  ".repeat(depth)
                    ));
                    self.block(els, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::While { label, cond, body } => {
                    if let Some(l) = label {
                        out.push_str(&format!("{}: ", self.label(*l)));
                    }
                    out.push_str(&format!("while {} {{\n", self.expr_at(cond, 0, depth)));
                    self.block(body, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::ForRange {
                    label,
                    counter,
                    range,
                    body,
                } => {
                    if let Some(l) = label {
                        out.push_str(&format!("{}: ", self.label(*l)));
                    }
                    out.push_str(&format!(
                        "for {} in {}{}{} {{\n",
                        name(&self.locals[*counter].name),
                        self.expr_at(&range.from, 0, depth),
                        if range.closed { "..=" } else { "..<" },
                        self.expr_at(&range.to, 0, depth)
                    ));
                    self.block(body, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::ForEach {
                    label,
                    binding: LoopBinding::One(local),
                    over,
                    kind,
                    body,
                    ..
                } => {
                    if let Some(label) = label {
                        out.push_str(&format!("{}: ", self.label(*label)));
                    }
                    out.push_str(&format!(
                        "for {} of {}{} {{\n",
                        name(&self.locals[*local].name),
                        self.expr_at(over, 0, depth),
                        match kind {
                            LoopKind::Consume => " #consume",
                            LoopKind::View => "",
                            LoopKind::Mut(MutPass::InPlace) => " #mut",
                            LoopKind::Mut(MutPass::CopyInOut) => " #mut #copy-in-out",
                        }
                    ));
                    self.block(body, depth + 1, out);
                    out.push_str(&format!("{}}}", "  ".repeat(depth)));
                }
                StmtKind::Return(e) => {
                    out.push_str("return");
                    if let Some(e) = e {
                        out.push(' ');
                        out.push_str(&self.expr_at(e, 0, depth));
                    }
                }
                StmtKind::Break(l) | StmtKind::Continue(l) => {
                    out.push_str(if matches!(st.kind, StmtKind::Break(_)) {
                        "break"
                    } else {
                        "continue"
                    });
                    if let Some(l) = l {
                        out.push_str(&format!(" {}", self.label(*l)));
                    }
                }
                StmtKind::Unreachable => out.push_str("unreachable"),
            }
            out.push_str(&flag(st.split, "split"));
            out.push('\n');
        }
    }
}
