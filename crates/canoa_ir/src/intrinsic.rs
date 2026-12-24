//! The prelude and `std` functions as intrinsics (`toolchain/ir.md`, section 7).

use canoa_base::Target;

use crate::{TargetSet, Type};

/// One variant for each key of `language/prelude-and-std.md`, in the order of its appendices. M1 has
/// the keys of the M1 declaration files (`crates/canoa_check/prelude/`); the variant name follows
/// section 7.2 (CD-ir-6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u16)]
pub enum Intrinsic {
    CorePrint,
    CoreAssert,
    CoreTestFail,
    CoreTestQuote,
    /// The line of the alias probe on standard error (TEST7, point 3; CD-ir-37).
    CoreProbe,
    /// Whether the alias probe still writes: its lines stop after 1 MiB.
    CoreProbeOn,
    CoreTestCheck,
    /// The check of a number or a `char` from native code; the result is the value (interop, section 9.4).
    CoreNativeIn,
    /// The cell of a shared variable with its first value (VAL7).
    CellNew,
    CoreTestFailEqual,
    CoreTrap,
    ErrorFrom,
    ErrorName,
    ErrorMessage,
    ErrorEq,
    ErrorShow,
    IntConstruct,
    IntParse,
    IntMIN,
    IntMAX,
    IntDiv,
    /// `T(x)`, `T.wrap(x)` and `x.div(y)` of a fixed width; the types give `T` (NUM3, NUM6).
    FixedConstruct,
    FixedWrap,
    FixedDiv,
    FloatConstruct,
    FloatNaN,
    FloatInfinity,
    MathFloor,
    MathCeil,
    MathTrunc,
    MathRound,
    MathSqrt,
    FloatParse,
    FloatIsNaN,
    FloatIsFinite,
    FloatToFixed,
    MathAbs,
    MathSign,
    MathMin,
    MathMax,
    MathSin,
    MathCos,
    MathTan,
    MathAsin,
    MathAcos,
    MathAtan,
    MathExp,
    MathLog,
    MathLog2,
    MathLog10,
    MathCbrt,
    MathAtan2,
    MathHypot,
    CharConstruct,
    CharCode,
    StringConstruct,
    StringCount,
    StringIsEmpty,
    BytesFrom,
    BytesToArray,
    BytesLength,
    BytesSlice,
    StringBytes,
    StringFromUtf8,
    StringChars,
    StringAt,
    StringSlice,
    StringIndexOf,
    StringLastIndexOf,
    StringIncludes,
    StringStartsWith,
    StringEndsWith,
    StringSplit,
    StringLines,
    StringTrim,
    StringTrimStart,
    StringTrimEnd,
    StringReplaceAll,
    StringToUpperCase,
    StringToLowerCase,
    StringPadStart,
    StringPadEnd,
    StringRepeat,
    StringBefore,
    StringAfter,
    StringBeforeLast,
    StringAfterLast,
    StringStripPrefix,
    StringStripSuffix,
    StringSplitOnce,
    ArrayLength,
    ArrayPush,
    ArrayAt,
    ArrayFirst,
    ArrayLast,
    ArrayPop,
    ArrayShift,
    ArrayUnshift,
    ArrayClear,
    ArraySwap,
    ArrayReverse,
    ArraySlice,
    ArraySplice,
    ArrayConcat,
    ArrayFilled,
    ArrayToReversed,
    ArrayEntries,
    ArrayIncludes,
    ArrayIndexOf,
    ArrayLastIndexOf,
    ArraySort,
    ArraySortCmp,
    ArrayToSorted,
    ArrayMin,
    ArrayMax,
    ArrayJoin,
    MapConstruct,
    MapConstructEntries,
    MapSize,
    MapGet,
    MapSet,
    MapHas,
    MapDelete,
    MapClear,
    MapKeys,
    MapValues,
    MapEntries,
    SetConstruct,
    SetConstructValues,
    SetSize,
    SetHas,
    SetAdd,
    SetDelete,
    SetClear,
    SetValues,
    TextwriterConstruct,
    TextwriterWrite,
    TextwriterToString,
    /// `a..<b` or `a..=b` as a value; the third argument says whether the range holds `b`.
    RangeNew,
    RangeReversed,
    RangeStep,
    ResultOk,
    ResultErr,
    /// `await t` of a `Task`.
    TaskWait,
    TaskAll,
    TimeNow,
    TimeMonotonic,
    TimeSleep,
    EnvGet,
    ProcessExit,
    ProcessArgs,
    HtmlEscape,
    JsonParse,
    JsonOpen,
    JsonItem,
    JsonKey,
    JsonField,
    JsonKind,
    JsonRead,
    JsonError,
    JsonMissing,
    JsonUnknown,
    JsonQuote,
    /// `JSON.stringify` of a value whose memory shape is its wire shape: TypeScript only.
    JsonStringify,
    JsonBase64,
    HttpHeadersConstruct,
    HttpHeadersGet,
    HttpHeadersSet,
    HttpHeadersEq,
    HttpHeadersShow,
    HttpFetch,
    HttpServe,
}

/// What lowering, the ownership pass and `legalize` know about one key.
pub struct IntrinsicInfo {
    pub key: &'static str,
    /// A method: argument 0 of the call is the receiver.
    pub receiver: bool,
    /// The receiver is `&self`: the call changes it.
    pub changes_receiver: bool,
    // spec gap: the chapter does not say whether `params` holds `self`. It holds the parameters after
    // `self`, because the receiver has its own fields.
    /// The parameters that the prelude text declares after `self`.
    pub params: &'static [ParamInfo],
    pub effect: Effect,
    /// The result is a view of the receiver (`@view`, VAL4).
    pub view_result: bool,
    /// The method has a consuming form (`@consuming`, VAL4, C-9).
    pub consuming: bool,
    /// The key has a native append form (CD-prelude-6).
    pub append_native: bool,
    pub chain: ChainRole,
    /// The targets where the key exists (STD4).
    pub targets: TargetSet,
}

/// The marks of a parameter in the prelude text.
pub struct ParamInfo {
    /// `@called`: a parameter of function type that is only called (VAL7).
    pub called: bool,
    /// `@stored`: the whole argument is stored (VAL5).
    pub stored: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// No change of a place, no trap, no input from outside.
    Pure,
    /// As `Pure`, but the call may trap.
    MayTrap,
    /// Any other key.
    Effect,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChainRole {
    None,
    Combinator,
    Reducer,
}

const PLAIN: ParamInfo = ParamInfo {
    called: false,
    stored: false,
};

/// A function or constant of the prelude with no mark and no receiver.
const fn global(key: &'static str, params: &'static [ParamInfo], effect: Effect) -> IntrinsicInfo {
    IntrinsicInfo {
        key,
        receiver: false,
        changes_receiver: false,
        params,
        effect,
        view_result: false,
        consuming: false,
        append_native: false,
        chain: ChainRole::None,
        targets: TargetSet::ALL,
    }
}

static TASK_WAIT: IntrinsicInfo = global("task.wait", &[PLAIN], Effect::Effect);
static TASK_ALL: IntrinsicInfo = global("task.all", &[PLAIN], Effect::Effect);
static TIME_NOW: IntrinsicInfo = global("time.now", &[], Effect::Effect);
static TIME_MONOTONIC: IntrinsicInfo = global("time.monotonic", &[], Effect::Effect);
static TIME_SLEEP: IntrinsicInfo = global("time.sleep", &[PLAIN], Effect::Effect);
static ENV_GET: IntrinsicInfo = global("env.get", &[PLAIN], Effect::Effect);
static PROCESS_EXIT: IntrinsicInfo = global("process.exit", &[PLAIN], Effect::Effect);
static PROCESS_ARGS: IntrinsicInfo = global("process.args", &[], Effect::Effect);
static HTML_ESCAPE: IntrinsicInfo = global("html.escape", &[PLAIN], Effect::Pure);
static JSON_PARSE: IntrinsicInfo = global("json.parse", &[PLAIN], Effect::Effect);
static JSON_OPEN: IntrinsicInfo = global("json.open", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static JSON_ITEM: IntrinsicInfo = global("json.item", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static JSON_KEY: IntrinsicInfo = global("json.key", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static JSON_FIELD: IntrinsicInfo = global("json.field", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static JSON_KIND: IntrinsicInfo = global("json.kind", &[PLAIN, PLAIN], Effect::Effect);
static JSON_READ: IntrinsicInfo = global("json.read", &[PLAIN, PLAIN], Effect::Effect);
static JSON_ERROR: IntrinsicInfo = global("json.error", &[PLAIN], Effect::Effect);
static JSON_MISSING: IntrinsicInfo = global("json.missing", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static JSON_UNKNOWN: IntrinsicInfo = global("json.unknown", &[PLAIN, PLAIN], Effect::Effect);
static JSON_QUOTE: IntrinsicInfo = global("json.quote", &[PLAIN], Effect::Pure);
static JSON_STRINGIFY: IntrinsicInfo = global("json.stringify", &[PLAIN], Effect::Pure);
static JSON_BASE64: IntrinsicInfo = global("json.base64", &[PLAIN], Effect::Pure);
static HTTP_HEADERS_CONSTRUCT: IntrinsicInfo = IntrinsicInfo {
    consuming: true,
    ..global("http.headers.construct", &[PLAIN], Effect::Pure)
};
static HTTP_HEADERS_GET: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("http.headers.get", &[PLAIN], Effect::Pure)
};
static HTTP_HEADERS_SET: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("http.headers.set", &[PLAIN, PLAIN], Effect::Effect)
};
static HTTP_HEADERS_EQ: IntrinsicInfo = global("http.headers.eq", &[PLAIN, PLAIN], Effect::Pure);
static HTTP_HEADERS_SHOW: IntrinsicInfo = global("http.headers.show", &[PLAIN], Effect::Pure);
static HTTP_FETCH: IntrinsicInfo = IntrinsicInfo {
    targets: TargetSet(1 << Target::Ts as u8),
    ..global("http.fetch", &[PLAIN], Effect::Effect)
};
static HTTP_SERVE: IntrinsicInfo = IntrinsicInfo {
    targets: TargetSet(1 << Target::Rust as u8),
    ..global("http.serve", &[PLAIN, PLAIN], Effect::Effect)
};
static CORE_PRINT: IntrinsicInfo = global("core.print", &[PLAIN], Effect::Effect);
static CORE_ASSERT: IntrinsicInfo = global("core.assert", &[PLAIN, PLAIN], Effect::MayTrap);
static CORE_NATIVE_IN: IntrinsicInfo = global("core.nativeIn", &[PLAIN], Effect::MayTrap);
static CORE_TRAP: IntrinsicInfo = global("core.trap", &[PLAIN], Effect::MayTrap);
static INT_CONSTRUCT: IntrinsicInfo = global("int.construct", &[PLAIN], Effect::MayTrap);
static INT_PARSE: IntrinsicInfo = global("int.parse", &[PLAIN], Effect::Pure);
static INT_MIN: IntrinsicInfo = global("int.MIN", &[], Effect::Pure);
static INT_MAX: IntrinsicInfo = global("int.MAX", &[], Effect::Pure);
static INT_DIV: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("int.div", &[PLAIN], Effect::MayTrap)
};
static FIXED_CONSTRUCT: IntrinsicInfo = global("fixed.construct", &[PLAIN], Effect::MayTrap);
static FIXED_WRAP: IntrinsicInfo = global("fixed.wrap", &[PLAIN], Effect::Pure);
static FIXED_DIV: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("fixed.div", &[PLAIN], Effect::MayTrap)
};
static FLOAT_CONSTRUCT: IntrinsicInfo = global("float.construct", &[PLAIN], Effect::Pure);
static FLOAT_NAN: IntrinsicInfo = global("float.NaN", &[], Effect::Pure);
static FLOAT_INFINITY: IntrinsicInfo = global("float.Infinity", &[], Effect::Pure);
static MATH_FLOOR: IntrinsicInfo = global("math.floor", &[PLAIN], Effect::MayTrap);
static MATH_CEIL: IntrinsicInfo = global("math.ceil", &[PLAIN], Effect::MayTrap);
static MATH_TRUNC: IntrinsicInfo = global("math.trunc", &[PLAIN], Effect::MayTrap);
static MATH_ROUND: IntrinsicInfo = global("math.round", &[PLAIN], Effect::MayTrap);
static MATH_SQRT: IntrinsicInfo = global("math.sqrt", &[PLAIN], Effect::Pure);
static FLOAT_PARSE: IntrinsicInfo = global("float.parse", &[PLAIN], Effect::Pure);
static FLOAT_IS_NA_N: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("float.isNaN", &[], Effect::Pure)
};
static FLOAT_IS_FINITE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("float.isFinite", &[], Effect::Pure)
};
static FLOAT_TO_FIXED: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("float.toFixed", &[PLAIN], Effect::MayTrap)
};
static MATH_ABS: IntrinsicInfo = global("math.abs", &[PLAIN], Effect::Pure);
static MATH_SIGN: IntrinsicInfo = global("math.sign", &[PLAIN], Effect::Pure);
static MATH_MIN: IntrinsicInfo = global("math.min", &[PLAIN, PLAIN], Effect::Pure);
static MATH_MAX: IntrinsicInfo = global("math.max", &[PLAIN, PLAIN], Effect::Pure);
static MATH_SIN: IntrinsicInfo = global("math.sin", &[PLAIN], Effect::Pure);
static MATH_COS: IntrinsicInfo = global("math.cos", &[PLAIN], Effect::Pure);
static MATH_TAN: IntrinsicInfo = global("math.tan", &[PLAIN], Effect::Pure);
static MATH_ASIN: IntrinsicInfo = global("math.asin", &[PLAIN], Effect::Pure);
static MATH_ACOS: IntrinsicInfo = global("math.acos", &[PLAIN], Effect::Pure);
static MATH_ATAN: IntrinsicInfo = global("math.atan", &[PLAIN], Effect::Pure);
static MATH_EXP: IntrinsicInfo = global("math.exp", &[PLAIN], Effect::Pure);
static MATH_LOG: IntrinsicInfo = global("math.log", &[PLAIN], Effect::Pure);
static MATH_LOG2: IntrinsicInfo = global("math.log2", &[PLAIN], Effect::Pure);
static MATH_LOG10: IntrinsicInfo = global("math.log10", &[PLAIN], Effect::Pure);
static MATH_CBRT: IntrinsicInfo = global("math.cbrt", &[PLAIN], Effect::Pure);
static MATH_ATAN2: IntrinsicInfo = global("math.atan2", &[PLAIN, PLAIN], Effect::Pure);
static MATH_HYPOT: IntrinsicInfo = global("math.hypot", &[PLAIN, PLAIN], Effect::Pure);
static CHAR_CONSTRUCT: IntrinsicInfo = global("char.construct", &[PLAIN], Effect::MayTrap);
static CHAR_CODE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("char.code", &[], Effect::Pure)
};
static STRING_CONSTRUCT: IntrinsicInfo = global("string.construct", &[PLAIN], Effect::Pure);

static STRING_COUNT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("string.count", &[], Effect::Pure)
};

/// A method of `string` besides `count` (STR3).
const fn text(key: &'static str, params: &'static [ParamInfo], effect: Effect) -> IntrinsicInfo {
    IntrinsicInfo {
        receiver: true,
        ..global(key, params, effect)
    }
}
static STRING_IS_EMPTY: IntrinsicInfo = text("string.isEmpty", &[], Effect::Pure);
static BYTES_FROM: IntrinsicInfo = global("bytes.from", &[PLAIN], Effect::Pure);
static BYTES_TO_ARRAY: IntrinsicInfo = text("bytes.toArray", &[], Effect::Pure);
static BYTES_LENGTH: IntrinsicInfo = text("bytes.length", &[], Effect::Pure);
static BYTES_SLICE: IntrinsicInfo = text("bytes.slice", &[PLAIN, PLAIN], Effect::Pure);
static STRING_BYTES: IntrinsicInfo = IntrinsicInfo {
    consuming: true,
    ..text("string.bytes", &[], Effect::Pure)
};
static STRING_FROM_UTF8: IntrinsicInfo = global("string.fromUtf8", &[PLAIN], Effect::Pure);
static STRING_CHARS: IntrinsicInfo = text("string.chars", &[], Effect::Pure);
static STRING_AT: IntrinsicInfo = text("string.at", &[PLAIN], Effect::Pure);
static STRING_SLICE: IntrinsicInfo = text("string.slice", &[PLAIN, PLAIN], Effect::Pure);
static STRING_INDEX_OF: IntrinsicInfo = text("string.indexOf", &[PLAIN], Effect::Pure);
static STRING_LAST_INDEX_OF: IntrinsicInfo = text("string.lastIndexOf", &[PLAIN], Effect::Pure);
static STRING_INCLUDES: IntrinsicInfo = text("string.includes", &[PLAIN], Effect::Pure);
static STRING_STARTS_WITH: IntrinsicInfo = text("string.startsWith", &[PLAIN], Effect::Pure);
static STRING_ENDS_WITH: IntrinsicInfo = text("string.endsWith", &[PLAIN], Effect::Pure);
static STRING_SPLIT: IntrinsicInfo = text("string.split", &[PLAIN], Effect::MayTrap);
static STRING_LINES: IntrinsicInfo = text("string.lines", &[], Effect::Pure);
static STRING_TRIM: IntrinsicInfo = IntrinsicInfo {
    view_result: true,
    ..text("string.trim", &[], Effect::Pure)
};
static STRING_TRIM_START: IntrinsicInfo = text("string.trimStart", &[], Effect::Pure);
static STRING_TRIM_END: IntrinsicInfo = text("string.trimEnd", &[], Effect::Pure);
static STRING_REPLACE_ALL: IntrinsicInfo = text("string.replaceAll", &[PLAIN, PLAIN], Effect::Pure);
static STRING_TO_UPPER_CASE: IntrinsicInfo = text("string.toUpperCase", &[], Effect::Pure);
static STRING_TO_LOWER_CASE: IntrinsicInfo = text("string.toLowerCase", &[], Effect::Pure);
static STRING_PAD_START: IntrinsicInfo = text("string.padStart", &[PLAIN, PLAIN], Effect::Pure);
static STRING_PAD_END: IntrinsicInfo = text("string.padEnd", &[PLAIN, PLAIN], Effect::Pure);
static STRING_REPEAT: IntrinsicInfo = text("string.repeat", &[PLAIN], Effect::MayTrap);
static STRING_BEFORE: IntrinsicInfo = text("string.before", &[PLAIN], Effect::Pure);
static STRING_AFTER: IntrinsicInfo = text("string.after", &[PLAIN], Effect::Pure);
static STRING_BEFORE_LAST: IntrinsicInfo = text("string.beforeLast", &[PLAIN], Effect::Pure);
static STRING_AFTER_LAST: IntrinsicInfo = text("string.afterLast", &[PLAIN], Effect::Pure);
static STRING_STRIP_PREFIX: IntrinsicInfo = text("string.stripPrefix", &[PLAIN], Effect::Pure);
static STRING_STRIP_SUFFIX: IntrinsicInfo = text("string.stripSuffix", &[PLAIN], Effect::Pure);
static STRING_SPLIT_ONCE: IntrinsicInfo = text("string.splitOnce", &[PLAIN], Effect::Pure);

/// The patterns of the intrinsics that [`number_signature`] describes.
#[macro_export]
macro_rules! number_intrinsics {
    () => {
        $crate::Intrinsic::FloatParse
            | $crate::Intrinsic::FloatIsNaN
            | $crate::Intrinsic::FloatIsFinite
            | $crate::Intrinsic::FloatToFixed
            | $crate::Intrinsic::MathAbs
            | $crate::Intrinsic::MathSign
            | $crate::Intrinsic::MathMin
            | $crate::Intrinsic::MathMax
            | $crate::Intrinsic::MathSin
            | $crate::Intrinsic::MathCos
            | $crate::Intrinsic::MathTan
            | $crate::Intrinsic::MathAsin
            | $crate::Intrinsic::MathAcos
            | $crate::Intrinsic::MathAtan
            | $crate::Intrinsic::MathExp
            | $crate::Intrinsic::MathLog
            | $crate::Intrinsic::MathLog2
            | $crate::Intrinsic::MathLog10
            | $crate::Intrinsic::MathCbrt
            | $crate::Intrinsic::MathAtan2
            | $crate::Intrinsic::MathHypot
            | $crate::Intrinsic::CharConstruct
            | $crate::Intrinsic::CharCode
    };
}

/// What a function on numbers and scalars takes, its receiver first, and gives. `exact` is the type
/// argument of `Math.abs` and its siblings.
pub fn number_signature(key: Intrinsic, exact: &Type) -> Option<(Vec<Type>, TextResult)> {
    const F: Type = Type::Float;
    let (parameters, result) = match key {
        Intrinsic::FloatParse => (vec![Type::String], TextResult::Optional(F)),
        Intrinsic::FloatIsNaN | Intrinsic::FloatIsFinite => {
            (vec![F], TextResult::Plain(Type::Bool))
        }
        Intrinsic::FloatToFixed => (vec![F, Type::Int], TextResult::Plain(Type::String)),
        Intrinsic::MathAbs | Intrinsic::MathSign => {
            (vec![exact.clone()], TextResult::Plain(exact.clone()))
        }
        Intrinsic::MathMin | Intrinsic::MathMax => (
            vec![exact.clone(), exact.clone()],
            TextResult::Plain(exact.clone()),
        ),
        Intrinsic::CharConstruct => (vec![Type::Int], TextResult::Plain(Type::Char)),
        Intrinsic::CharCode => (vec![Type::Char], TextResult::Plain(Type::Int)),
        Intrinsic::MathAtan2 | Intrinsic::MathHypot => (vec![F, F], TextResult::Plain(F)),
        Intrinsic::MathSin
        | Intrinsic::MathCos
        | Intrinsic::MathTan
        | Intrinsic::MathAsin
        | Intrinsic::MathAcos
        | Intrinsic::MathAtan
        | Intrinsic::MathExp
        | Intrinsic::MathLog
        | Intrinsic::MathLog2
        | Intrinsic::MathLog10
        | Intrinsic::MathCbrt => (vec![F], TextResult::Plain(F)),
        _ => return None,
    };
    Some((parameters, result))
}

/// The patterns of the intrinsics that [`text_signature`] describes.
#[macro_export]
macro_rules! text_intrinsics {
    () => {
        $crate::Intrinsic::StringIsEmpty
            | $crate::Intrinsic::BytesFrom
            | $crate::Intrinsic::BytesToArray
            | $crate::Intrinsic::BytesLength
            | $crate::Intrinsic::BytesSlice
            | $crate::Intrinsic::StringBytes
            | $crate::Intrinsic::StringFromUtf8
            | $crate::Intrinsic::StringChars
            | $crate::Intrinsic::StringAt
            | $crate::Intrinsic::StringSlice
            | $crate::Intrinsic::StringIndexOf
            | $crate::Intrinsic::StringLastIndexOf
            | $crate::Intrinsic::StringIncludes
            | $crate::Intrinsic::StringStartsWith
            | $crate::Intrinsic::StringEndsWith
            | $crate::Intrinsic::StringSplit
            | $crate::Intrinsic::StringLines
            | $crate::Intrinsic::StringTrim
            | $crate::Intrinsic::StringTrimStart
            | $crate::Intrinsic::StringTrimEnd
            | $crate::Intrinsic::StringReplaceAll
            | $crate::Intrinsic::StringToUpperCase
            | $crate::Intrinsic::StringToLowerCase
            | $crate::Intrinsic::StringPadStart
            | $crate::Intrinsic::StringPadEnd
            | $crate::Intrinsic::StringRepeat
            | $crate::Intrinsic::StringBefore
            | $crate::Intrinsic::StringAfter
            | $crate::Intrinsic::StringBeforeLast
            | $crate::Intrinsic::StringAfterLast
            | $crate::Intrinsic::StringStripPrefix
            | $crate::Intrinsic::StringStripSuffix
            | $crate::Intrinsic::StringSplitOnce
    };
}

/// The type of the first argument of an intrinsic that [`text_signature`] describes.
pub fn text_receiver(key: Intrinsic) -> Type {
    match key {
        Intrinsic::BytesToArray
        | Intrinsic::BytesLength
        | Intrinsic::BytesSlice
        | Intrinsic::StringFromUtf8 => Type::Bytes,
        _ => Type::String,
    }
}

/// What a method of `string` or `Bytes` takes after the receiver and gives.
pub fn text_signature(key: Intrinsic) -> Option<(&'static [Type], TextResult)> {
    const S: Type = Type::String;
    const I: Type = Type::Int;
    Some(match key {
        Intrinsic::StringIsEmpty => (&[], TextResult::Plain(Type::Bool)),
        Intrinsic::BytesToArray => (&[], TextResult::Array(Type::Fixed(canoa_base::Fixed::U8))),
        Intrinsic::BytesLength => (&[], TextResult::Plain(I)),
        Intrinsic::BytesSlice => (&[I, I], TextResult::Plain(Type::Bytes)),
        Intrinsic::StringBytes => (&[], TextResult::Plain(Type::Bytes)),
        Intrinsic::StringFromUtf8 => (&[], TextResult::Optional(S)),
        Intrinsic::StringChars => (&[], TextResult::Array(Type::Char)),
        Intrinsic::StringAt => (&[I], TextResult::Optional(Type::Char)),
        Intrinsic::StringSlice => (&[I, I], TextResult::Plain(S)),
        Intrinsic::StringIndexOf | Intrinsic::StringLastIndexOf => (&[S], TextResult::Optional(I)),
        Intrinsic::StringIncludes | Intrinsic::StringStartsWith | Intrinsic::StringEndsWith => {
            (&[S], TextResult::Plain(Type::Bool))
        }
        Intrinsic::StringSplit => (&[S], TextResult::Array(S)),
        Intrinsic::StringLines => (&[], TextResult::Array(S)),
        Intrinsic::StringTrim
        | Intrinsic::StringTrimStart
        | Intrinsic::StringTrimEnd
        | Intrinsic::StringToUpperCase
        | Intrinsic::StringToLowerCase => (&[], TextResult::Plain(S)),
        Intrinsic::StringReplaceAll => (&[S, S], TextResult::Plain(S)),
        Intrinsic::StringPadStart | Intrinsic::StringPadEnd => (&[I, S], TextResult::Plain(S)),
        Intrinsic::StringRepeat => (&[I], TextResult::Plain(S)),
        Intrinsic::StringBefore
        | Intrinsic::StringAfter
        | Intrinsic::StringBeforeLast
        | Intrinsic::StringAfterLast
        | Intrinsic::StringStripPrefix
        | Intrinsic::StringStripSuffix => (&[S], TextResult::Optional(S)),
        Intrinsic::StringSplitOnce => (&[S], TextResult::Pair),
        _ => return None,
    })
}

/// The result type of a method of `string`.
pub enum TextResult {
    Plain(Type),
    Optional(Type),
    Array(Type),
    /// `[string, string]?`
    Pair,
}

static ARRAY_JOIN: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("array.join", &[PLAIN], Effect::Pure)
};
static RESULT_OK: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("result.ok", &[], Effect::Pure)
};
static RESULT_ERR: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("result.err", &[], Effect::Pure)
};
static ARRAY_SORT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.sort", &[], Effect::Effect)
};
static ARRAY_SORT_CMP: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.sort.cmp", &[PLAIN], Effect::Effect)
};
static ARRAY_TO_SORTED: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("array.toSorted", &[], Effect::Pure)
};
static ARRAY_MIN: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.min", &[], Effect::Pure)
};
static ARRAY_MAX: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.max", &[], Effect::Pure)
};
static ARRAY_FILLED: IntrinsicInfo = global("array.filled", &[PLAIN, PLAIN], Effect::MayTrap);
static ARRAY_TO_REVERSED: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("array.toReversed", &[], Effect::Pure)
};
static ARRAY_ENTRIES: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("array.entries", &[], Effect::Pure)
};
static ARRAY_INCLUDES: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.includes", &[PLAIN], Effect::Pure)
};
static ARRAY_INDEX_OF: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.indexOf", &[PLAIN], Effect::Pure)
};
static ARRAY_LAST_INDEX_OF: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.lastIndexOf", &[PLAIN], Effect::Pure)
};
static ARRAY_LENGTH: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    chain: ChainRole::Reducer,
    ..global("array.length", &[], Effect::Pure)
};
static ARRAY_SLICE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("array.slice", &[PLAIN, PLAIN], Effect::Pure)
};
static ARRAY_AT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("array.at", &[PLAIN], Effect::Pure)
};
static ARRAY_PUSH: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global(
        "array.push",
        &[ParamInfo {
            called: false,
            stored: true,
        }],
        Effect::Effect,
    )
};

static ARRAY_FIRST: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("array.first", &[], Effect::Pure)
};
static ARRAY_LAST: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("array.last", &[], Effect::Pure)
};
static ARRAY_POP: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.pop", &[], Effect::Effect)
};
static ARRAY_SHIFT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.shift", &[], Effect::Effect)
};
static ARRAY_UNSHIFT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global(
        "array.unshift",
        &[ParamInfo {
            called: false,
            stored: true,
        }],
        Effect::Effect,
    )
};
static ARRAY_SPLICE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global(
        "array.splice",
        &[
            PLAIN,
            PLAIN,
            ParamInfo {
                called: false,
                stored: true,
            },
        ],
        Effect::Effect,
    )
};
static ERROR_FROM: IntrinsicInfo = global(
    "error.from",
    &[
        ParamInfo {
            stored: true,
            ..PLAIN
        },
        ParamInfo {
            stored: true,
            ..PLAIN
        },
    ],
    Effect::Pure,
);
static ERROR_NAME: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("error.name", &[], Effect::Pure)
};
static ERROR_MESSAGE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("error.message", &[], Effect::Pure)
};
static ERROR_EQ: IntrinsicInfo = global("error.eq", &[PLAIN, PLAIN], Effect::Pure);
static ERROR_SHOW: IntrinsicInfo = global("error.show", &[PLAIN], Effect::Pure);
static ARRAY_CONCAT: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global(
        "array.concat",
        &[ParamInfo {
            called: false,
            stored: true,
        }],
        Effect::Pure,
    )
};
static CORE_TEST_CHECK: IntrinsicInfo = global("core.testCheck", &[PLAIN], Effect::MayTrap);
static CELL_NEW: IntrinsicInfo = global(
    "cell.new",
    &[ParamInfo {
        called: false,
        stored: true,
    }],
    Effect::Pure,
);
static CORE_TEST_QUOTE: IntrinsicInfo = global("core.testQuote", &[PLAIN], Effect::Pure);
static CORE_PROBE: IntrinsicInfo =
    global("core.probe", &[PLAIN, PLAIN, PLAIN, PLAIN], Effect::Effect);
static CORE_PROBE_ON: IntrinsicInfo = global("core.probeOn", &[], Effect::Effect);
static CORE_TEST_FAIL: IntrinsicInfo = global("core.testFail", &[PLAIN, PLAIN], Effect::Effect);
static CORE_TEST_FAIL_EQUAL: IntrinsicInfo =
    global("core.testFailEqual", &[PLAIN, PLAIN, PLAIN], Effect::Effect);
static ARRAY_CLEAR: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.clear", &[], Effect::Effect)
};
static ARRAY_SWAP: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.swap", &[PLAIN, PLAIN], Effect::Effect)
};
static MAP_CONSTRUCT: IntrinsicInfo = global("map.construct", &[], Effect::Pure);
static MAP_CONSTRUCT_ENTRIES: IntrinsicInfo = global(
    "map.constructEntries",
    &[ParamInfo {
        called: false,
        stored: true,
    }],
    Effect::MayTrap,
);
static MAP_SIZE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("map.size", &[], Effect::Pure)
};
static MAP_GET: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    view_result: true,
    ..global("map.get", &[PLAIN], Effect::Pure)
};
static MAP_SET: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global(
        "map.set",
        &[
            ParamInfo {
                called: false,
                stored: true,
            },
            ParamInfo {
                called: false,
                stored: true,
            },
        ],
        Effect::MayTrap,
    )
};
static MAP_HAS: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("map.has", &[PLAIN], Effect::Pure)
};
static MAP_DELETE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("map.delete", &[PLAIN], Effect::Effect)
};
static MAP_CLEAR: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("map.clear", &[], Effect::Effect)
};
static MAP_KEYS: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("map.keys", &[], Effect::Pure)
};
static MAP_VALUES: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("map.values", &[], Effect::Pure)
};
static MAP_ENTRIES: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("map.entries", &[], Effect::Pure)
};
static SET_CONSTRUCT: IntrinsicInfo = global("set.construct", &[], Effect::Pure);
static SET_CONSTRUCT_VALUES: IntrinsicInfo = global(
    "set.constructValues",
    &[ParamInfo {
        called: false,
        stored: true,
    }],
    Effect::MayTrap,
);
static SET_SIZE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("set.size", &[], Effect::Pure)
};
static SET_HAS: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("set.has", &[PLAIN], Effect::Pure)
};
static SET_ADD: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global(
        "set.add",
        &[ParamInfo {
            called: false,
            stored: true,
        }],
        Effect::MayTrap,
    )
};
static SET_DELETE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("set.delete", &[PLAIN], Effect::Effect)
};
static SET_CLEAR: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("set.clear", &[], Effect::Effect)
};
static SET_VALUES: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("set.values", &[], Effect::Pure)
};
/// With an argument, a copy of that writer.
static TEXT_WRITER_CONSTRUCT: IntrinsicInfo = global("textwriter.construct", &[], Effect::Pure);
static TEXT_WRITER_WRITE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("textwriter.write", &[PLAIN], Effect::Effect)
};
static TEXT_WRITER_TO_STRING: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    consuming: true,
    ..global("textwriter.toString", &[], Effect::Pure)
};
static RANGE_NEW: IntrinsicInfo = global("range.new", &[PLAIN, PLAIN, PLAIN], Effect::Pure);
static RANGE_REVERSED: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("range.reversed", &[], Effect::Pure)
};
static RANGE_STEP: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    ..global("range.step", &[PLAIN], Effect::MayTrap)
};
static ARRAY_REVERSE: IntrinsicInfo = IntrinsicInfo {
    receiver: true,
    changes_receiver: true,
    ..global("array.reverse", &[], Effect::Effect)
};

/// One `match` with no `_` arm.
pub fn info(key: Intrinsic) -> &'static IntrinsicInfo {
    match key {
        Intrinsic::ErrorFrom => &ERROR_FROM,
        Intrinsic::ErrorName => &ERROR_NAME,
        Intrinsic::ErrorMessage => &ERROR_MESSAGE,
        Intrinsic::ErrorEq => &ERROR_EQ,
        Intrinsic::ErrorShow => &ERROR_SHOW,
        Intrinsic::CorePrint => &CORE_PRINT,
        Intrinsic::CoreAssert => &CORE_ASSERT,
        Intrinsic::CoreTestCheck => &CORE_TEST_CHECK,
        Intrinsic::CoreNativeIn => &CORE_NATIVE_IN,
        Intrinsic::CellNew => &CELL_NEW,
        Intrinsic::CoreTestQuote => &CORE_TEST_QUOTE,
        Intrinsic::CoreProbe => &CORE_PROBE,
        Intrinsic::CoreProbeOn => &CORE_PROBE_ON,
        Intrinsic::CoreTestFail => &CORE_TEST_FAIL,
        Intrinsic::CoreTestFailEqual => &CORE_TEST_FAIL_EQUAL,
        Intrinsic::CoreTrap => &CORE_TRAP,
        Intrinsic::IntConstruct => &INT_CONSTRUCT,
        Intrinsic::IntParse => &INT_PARSE,
        Intrinsic::IntMIN => &INT_MIN,
        Intrinsic::IntMAX => &INT_MAX,
        Intrinsic::IntDiv => &INT_DIV,
        Intrinsic::FixedConstruct => &FIXED_CONSTRUCT,
        Intrinsic::FixedWrap => &FIXED_WRAP,
        Intrinsic::FixedDiv => &FIXED_DIV,
        Intrinsic::FloatConstruct => &FLOAT_CONSTRUCT,
        Intrinsic::FloatNaN => &FLOAT_NAN,
        Intrinsic::FloatInfinity => &FLOAT_INFINITY,
        Intrinsic::MathFloor => &MATH_FLOOR,
        Intrinsic::MathCeil => &MATH_CEIL,
        Intrinsic::MathTrunc => &MATH_TRUNC,
        Intrinsic::MathRound => &MATH_ROUND,
        Intrinsic::MathSqrt => &MATH_SQRT,
        Intrinsic::FloatParse => &FLOAT_PARSE,
        Intrinsic::FloatIsNaN => &FLOAT_IS_NA_N,
        Intrinsic::FloatIsFinite => &FLOAT_IS_FINITE,
        Intrinsic::FloatToFixed => &FLOAT_TO_FIXED,
        Intrinsic::MathAbs => &MATH_ABS,
        Intrinsic::MathSign => &MATH_SIGN,
        Intrinsic::MathMin => &MATH_MIN,
        Intrinsic::MathMax => &MATH_MAX,
        Intrinsic::MathSin => &MATH_SIN,
        Intrinsic::MathCos => &MATH_COS,
        Intrinsic::MathTan => &MATH_TAN,
        Intrinsic::MathAsin => &MATH_ASIN,
        Intrinsic::MathAcos => &MATH_ACOS,
        Intrinsic::MathAtan => &MATH_ATAN,
        Intrinsic::MathExp => &MATH_EXP,
        Intrinsic::MathLog => &MATH_LOG,
        Intrinsic::MathLog2 => &MATH_LOG2,
        Intrinsic::MathLog10 => &MATH_LOG10,
        Intrinsic::MathCbrt => &MATH_CBRT,
        Intrinsic::MathAtan2 => &MATH_ATAN2,
        Intrinsic::MathHypot => &MATH_HYPOT,
        Intrinsic::CharConstruct => &CHAR_CONSTRUCT,
        Intrinsic::CharCode => &CHAR_CODE,
        Intrinsic::StringConstruct => &STRING_CONSTRUCT,
        Intrinsic::StringCount => &STRING_COUNT,
        Intrinsic::StringIsEmpty => &STRING_IS_EMPTY,
        Intrinsic::BytesFrom => &BYTES_FROM,
        Intrinsic::BytesToArray => &BYTES_TO_ARRAY,
        Intrinsic::BytesLength => &BYTES_LENGTH,
        Intrinsic::BytesSlice => &BYTES_SLICE,
        Intrinsic::StringBytes => &STRING_BYTES,
        Intrinsic::StringFromUtf8 => &STRING_FROM_UTF8,
        Intrinsic::StringChars => &STRING_CHARS,
        Intrinsic::StringAt => &STRING_AT,
        Intrinsic::StringSlice => &STRING_SLICE,
        Intrinsic::StringIndexOf => &STRING_INDEX_OF,
        Intrinsic::StringLastIndexOf => &STRING_LAST_INDEX_OF,
        Intrinsic::StringIncludes => &STRING_INCLUDES,
        Intrinsic::StringStartsWith => &STRING_STARTS_WITH,
        Intrinsic::StringEndsWith => &STRING_ENDS_WITH,
        Intrinsic::StringSplit => &STRING_SPLIT,
        Intrinsic::StringLines => &STRING_LINES,
        Intrinsic::StringTrim => &STRING_TRIM,
        Intrinsic::StringTrimStart => &STRING_TRIM_START,
        Intrinsic::StringTrimEnd => &STRING_TRIM_END,
        Intrinsic::StringReplaceAll => &STRING_REPLACE_ALL,
        Intrinsic::StringToUpperCase => &STRING_TO_UPPER_CASE,
        Intrinsic::StringToLowerCase => &STRING_TO_LOWER_CASE,
        Intrinsic::StringPadStart => &STRING_PAD_START,
        Intrinsic::StringPadEnd => &STRING_PAD_END,
        Intrinsic::StringRepeat => &STRING_REPEAT,
        Intrinsic::StringBefore => &STRING_BEFORE,
        Intrinsic::StringAfter => &STRING_AFTER,
        Intrinsic::StringBeforeLast => &STRING_BEFORE_LAST,
        Intrinsic::StringAfterLast => &STRING_AFTER_LAST,
        Intrinsic::StringStripPrefix => &STRING_STRIP_PREFIX,
        Intrinsic::StringStripSuffix => &STRING_STRIP_SUFFIX,
        Intrinsic::StringSplitOnce => &STRING_SPLIT_ONCE,
        Intrinsic::ArrayLength => &ARRAY_LENGTH,
        Intrinsic::ArrayPush => &ARRAY_PUSH,
        Intrinsic::ArrayAt => &ARRAY_AT,
        Intrinsic::ArrayFirst => &ARRAY_FIRST,
        Intrinsic::ArrayLast => &ARRAY_LAST,
        Intrinsic::ArrayPop => &ARRAY_POP,
        Intrinsic::ArrayShift => &ARRAY_SHIFT,
        Intrinsic::ArrayUnshift => &ARRAY_UNSHIFT,
        Intrinsic::ArrayClear => &ARRAY_CLEAR,
        Intrinsic::ArraySwap => &ARRAY_SWAP,
        Intrinsic::ArrayReverse => &ARRAY_REVERSE,
        Intrinsic::ArraySlice => &ARRAY_SLICE,
        Intrinsic::ArraySplice => &ARRAY_SPLICE,
        Intrinsic::ArrayConcat => &ARRAY_CONCAT,
        Intrinsic::ArrayFilled => &ARRAY_FILLED,
        Intrinsic::ArrayToReversed => &ARRAY_TO_REVERSED,
        Intrinsic::ArrayEntries => &ARRAY_ENTRIES,
        Intrinsic::ArrayIncludes => &ARRAY_INCLUDES,
        Intrinsic::ArrayIndexOf => &ARRAY_INDEX_OF,
        Intrinsic::ArrayLastIndexOf => &ARRAY_LAST_INDEX_OF,
        Intrinsic::ArraySort => &ARRAY_SORT,
        Intrinsic::ArraySortCmp => &ARRAY_SORT_CMP,
        Intrinsic::ArrayToSorted => &ARRAY_TO_SORTED,
        Intrinsic::ArrayMin => &ARRAY_MIN,
        Intrinsic::ArrayMax => &ARRAY_MAX,
        Intrinsic::ArrayJoin => &ARRAY_JOIN,
        Intrinsic::MapConstruct => &MAP_CONSTRUCT,
        Intrinsic::MapConstructEntries => &MAP_CONSTRUCT_ENTRIES,
        Intrinsic::MapSize => &MAP_SIZE,
        Intrinsic::MapGet => &MAP_GET,
        Intrinsic::MapSet => &MAP_SET,
        Intrinsic::MapHas => &MAP_HAS,
        Intrinsic::MapDelete => &MAP_DELETE,
        Intrinsic::MapClear => &MAP_CLEAR,
        Intrinsic::MapKeys => &MAP_KEYS,
        Intrinsic::MapValues => &MAP_VALUES,
        Intrinsic::MapEntries => &MAP_ENTRIES,
        Intrinsic::SetConstruct => &SET_CONSTRUCT,
        Intrinsic::SetConstructValues => &SET_CONSTRUCT_VALUES,
        Intrinsic::SetSize => &SET_SIZE,
        Intrinsic::SetHas => &SET_HAS,
        Intrinsic::SetAdd => &SET_ADD,
        Intrinsic::SetDelete => &SET_DELETE,
        Intrinsic::SetClear => &SET_CLEAR,
        Intrinsic::SetValues => &SET_VALUES,
        Intrinsic::TextwriterConstruct => &TEXT_WRITER_CONSTRUCT,
        Intrinsic::TextwriterWrite => &TEXT_WRITER_WRITE,
        Intrinsic::TextwriterToString => &TEXT_WRITER_TO_STRING,
        Intrinsic::RangeNew => &RANGE_NEW,
        Intrinsic::RangeReversed => &RANGE_REVERSED,
        Intrinsic::RangeStep => &RANGE_STEP,
        Intrinsic::ResultOk => &RESULT_OK,
        Intrinsic::ResultErr => &RESULT_ERR,
        Intrinsic::TaskWait => &TASK_WAIT,
        Intrinsic::TaskAll => &TASK_ALL,
        Intrinsic::TimeNow => &TIME_NOW,
        Intrinsic::TimeMonotonic => &TIME_MONOTONIC,
        Intrinsic::TimeSleep => &TIME_SLEEP,
        Intrinsic::EnvGet => &ENV_GET,
        Intrinsic::JsonParse => &JSON_PARSE,
        Intrinsic::JsonOpen => &JSON_OPEN,
        Intrinsic::JsonItem => &JSON_ITEM,
        Intrinsic::JsonKey => &JSON_KEY,
        Intrinsic::JsonField => &JSON_FIELD,
        Intrinsic::JsonKind => &JSON_KIND,
        Intrinsic::JsonRead => &JSON_READ,
        Intrinsic::JsonError => &JSON_ERROR,
        Intrinsic::JsonMissing => &JSON_MISSING,
        Intrinsic::JsonUnknown => &JSON_UNKNOWN,
        Intrinsic::JsonQuote => &JSON_QUOTE,
        Intrinsic::JsonStringify => &JSON_STRINGIFY,
        Intrinsic::JsonBase64 => &JSON_BASE64,
        Intrinsic::HttpHeadersConstruct => &HTTP_HEADERS_CONSTRUCT,
        Intrinsic::HttpHeadersGet => &HTTP_HEADERS_GET,
        Intrinsic::HttpHeadersSet => &HTTP_HEADERS_SET,
        Intrinsic::HttpHeadersEq => &HTTP_HEADERS_EQ,
        Intrinsic::HttpHeadersShow => &HTTP_HEADERS_SHOW,
        Intrinsic::HttpFetch => &HTTP_FETCH,
        Intrinsic::HttpServe => &HTTP_SERVE,
        Intrinsic::ProcessExit => &PROCESS_EXIT,
        Intrinsic::ProcessArgs => &PROCESS_ARGS,
        Intrinsic::HtmlEscape => &HTML_ESCAPE,
    }
}

/// The operations of the made functions of `json.encode` and `json.decode`.
#[macro_export]
macro_rules! json_intrinsics {
    () => {
        $crate::Intrinsic::JsonParse
            | $crate::Intrinsic::JsonOpen
            | $crate::Intrinsic::JsonItem
            | $crate::Intrinsic::JsonKey
            | $crate::Intrinsic::JsonField
            | $crate::Intrinsic::JsonKind
            | $crate::Intrinsic::JsonRead
            | $crate::Intrinsic::JsonError
            | $crate::Intrinsic::JsonMissing
            | $crate::Intrinsic::JsonUnknown
            | $crate::Intrinsic::JsonQuote
            | $crate::Intrinsic::JsonStringify
            | $crate::Intrinsic::JsonBase64
    };
}

/// The operations of `std:http`.
#[macro_export]
macro_rules! http_intrinsics {
    () => {
        $crate::Intrinsic::HttpHeadersConstruct
            | $crate::Intrinsic::HttpHeadersGet
            | $crate::Intrinsic::HttpHeadersSet
            | $crate::Intrinsic::HttpHeadersEq
            | $crate::Intrinsic::HttpHeadersShow
            | $crate::Intrinsic::HttpFetch
            | $crate::Intrinsic::HttpServe
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use Intrinsic as I;

    const ALL: [Intrinsic; 172] = [
        I::CorePrint,
        I::CoreAssert,
        I::CoreTestFail,
        I::CoreTestQuote,
        I::CoreProbe,
        I::CoreProbeOn,
        I::CoreTestCheck,
        I::CoreNativeIn,
        I::CellNew,
        I::CoreTestFailEqual,
        I::CoreTrap,
        I::ErrorFrom,
        I::ErrorName,
        I::ErrorMessage,
        I::ErrorEq,
        I::ErrorShow,
        I::IntConstruct,
        I::IntParse,
        I::IntMIN,
        I::IntMAX,
        I::IntDiv,
        I::FixedConstruct,
        I::FixedWrap,
        I::FixedDiv,
        I::FloatConstruct,
        I::FloatNaN,
        I::FloatInfinity,
        I::MathFloor,
        I::MathCeil,
        I::MathTrunc,
        I::MathRound,
        I::MathSqrt,
        I::FloatParse,
        I::FloatIsNaN,
        I::FloatIsFinite,
        I::FloatToFixed,
        I::MathAbs,
        I::MathSign,
        I::MathMin,
        I::MathMax,
        I::MathSin,
        I::MathCos,
        I::MathTan,
        I::MathAsin,
        I::MathAcos,
        I::MathAtan,
        I::MathExp,
        I::MathLog,
        I::MathLog2,
        I::MathLog10,
        I::MathCbrt,
        I::MathAtan2,
        I::MathHypot,
        I::CharConstruct,
        I::CharCode,
        I::StringConstruct,
        I::StringCount,
        I::StringIsEmpty,
        I::BytesFrom,
        I::BytesToArray,
        I::BytesLength,
        I::BytesSlice,
        I::StringBytes,
        I::StringFromUtf8,
        I::StringChars,
        I::StringAt,
        I::StringSlice,
        I::StringIndexOf,
        I::StringLastIndexOf,
        I::StringIncludes,
        I::StringStartsWith,
        I::StringEndsWith,
        I::StringSplit,
        I::StringLines,
        I::StringTrim,
        I::StringTrimStart,
        I::StringTrimEnd,
        I::StringReplaceAll,
        I::StringToUpperCase,
        I::StringToLowerCase,
        I::StringPadStart,
        I::StringPadEnd,
        I::StringRepeat,
        I::StringBefore,
        I::StringAfter,
        I::StringBeforeLast,
        I::StringAfterLast,
        I::StringStripPrefix,
        I::StringStripSuffix,
        I::StringSplitOnce,
        I::ArrayLength,
        I::ArrayPush,
        I::ArrayAt,
        I::ArrayFirst,
        I::ArrayLast,
        I::ArrayPop,
        I::ArrayShift,
        I::ArrayUnshift,
        I::ArrayClear,
        I::ArraySwap,
        I::ArrayReverse,
        I::ArraySlice,
        I::ArraySplice,
        I::ArrayConcat,
        I::ArrayFilled,
        I::ArrayToReversed,
        I::ArrayEntries,
        I::ArrayIncludes,
        I::ArrayIndexOf,
        I::ArrayLastIndexOf,
        I::ArraySort,
        I::ArraySortCmp,
        I::ArrayToSorted,
        I::ArrayMin,
        I::ArrayMax,
        I::ArrayJoin,
        I::MapConstruct,
        I::MapConstructEntries,
        I::MapSize,
        I::MapGet,
        I::MapSet,
        I::MapHas,
        I::MapDelete,
        I::MapClear,
        I::MapKeys,
        I::MapValues,
        I::MapEntries,
        I::SetConstruct,
        I::SetConstructValues,
        I::SetSize,
        I::SetHas,
        I::SetAdd,
        I::SetDelete,
        I::SetClear,
        I::SetValues,
        I::TextwriterConstruct,
        I::TextwriterWrite,
        I::TextwriterToString,
        I::RangeNew,
        I::RangeReversed,
        I::RangeStep,
        I::ResultOk,
        I::ResultErr,
        I::TaskWait,
        I::TaskAll,
        I::TimeNow,
        I::TimeMonotonic,
        I::TimeSleep,
        I::EnvGet,
        I::ProcessExit,
        I::ProcessArgs,
        I::HtmlEscape,
        I::JsonParse,
        I::JsonOpen,
        I::JsonItem,
        I::JsonKey,
        I::JsonField,
        I::JsonKind,
        I::JsonRead,
        I::JsonError,
        I::JsonMissing,
        I::JsonUnknown,
        I::JsonQuote,
        I::JsonStringify,
        I::JsonBase64,
        I::HttpHeadersConstruct,
        I::HttpHeadersGet,
        I::HttpHeadersSet,
        I::HttpHeadersEq,
        I::HttpHeadersShow,
        I::HttpFetch,
        I::HttpServe,
    ];

    /// The rule of section 7.2: split the key at each `.`, write the first character of each part in upper case.
    fn variant_name(key: &str) -> String {
        key.split('.')
            .map(|part| part[..1].to_uppercase() + &part[1..])
            .collect()
    }

    #[test]
    fn each_variant_is_named_after_its_key() {
        for (i, key) in ALL.into_iter().enumerate() {
            assert_eq!(key as usize, i, "ALL follows the order of the enum");
            assert_eq!(format!("{key:?}"), variant_name(info(key).key));
        }
        let mut names: Vec<_> = ALL.iter().map(|&key| variant_name(info(key).key)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ALL.len(), "two keys give one variant name");
    }

    #[test]
    fn only_a_method_has_a_receiver() {
        let methods: Vec<_> = ALL.into_iter().filter(|&key| info(key).receiver).collect();
        assert_eq!(
            methods,
            [
                I::ErrorName,
                I::ErrorMessage,
                I::IntDiv,
                I::FixedDiv,
                I::FloatIsNaN,
                I::FloatIsFinite,
                I::FloatToFixed,
                I::CharCode,
                I::StringCount,
                I::StringIsEmpty,
                I::BytesToArray,
                I::BytesLength,
                I::BytesSlice,
                I::StringBytes,
                I::StringChars,
                I::StringAt,
                I::StringSlice,
                I::StringIndexOf,
                I::StringLastIndexOf,
                I::StringIncludes,
                I::StringStartsWith,
                I::StringEndsWith,
                I::StringSplit,
                I::StringLines,
                I::StringTrim,
                I::StringTrimStart,
                I::StringTrimEnd,
                I::StringReplaceAll,
                I::StringToUpperCase,
                I::StringToLowerCase,
                I::StringPadStart,
                I::StringPadEnd,
                I::StringRepeat,
                I::StringBefore,
                I::StringAfter,
                I::StringBeforeLast,
                I::StringAfterLast,
                I::StringStripPrefix,
                I::StringStripSuffix,
                I::StringSplitOnce,
                I::ArrayLength,
                I::ArrayPush,
                I::ArrayAt,
                I::ArrayFirst,
                I::ArrayLast,
                I::ArrayPop,
                I::ArrayShift,
                I::ArrayUnshift,
                I::ArrayClear,
                I::ArraySwap,
                I::ArrayReverse,
                I::ArraySlice,
                I::ArraySplice,
                I::ArrayConcat,
                I::ArrayToReversed,
                I::ArrayEntries,
                I::ArrayIncludes,
                I::ArrayIndexOf,
                I::ArrayLastIndexOf,
                I::ArraySort,
                I::ArraySortCmp,
                I::ArrayToSorted,
                I::ArrayMin,
                I::ArrayMax,
                I::ArrayJoin,
                I::MapSize,
                I::MapGet,
                I::MapSet,
                I::MapHas,
                I::MapDelete,
                I::MapClear,
                I::MapKeys,
                I::MapValues,
                I::MapEntries,
                I::SetSize,
                I::SetHas,
                I::SetAdd,
                I::SetDelete,
                I::SetClear,
                I::SetValues,
                I::TextwriterWrite,
                I::TextwriterToString,
                I::RangeReversed,
                I::RangeStep,
                I::ResultOk,
                I::ResultErr,
                I::HttpHeadersGet,
                I::HttpHeadersSet,
            ]
        );
        let mutating: Vec<_> = ALL
            .into_iter()
            .filter(|&key| info(key).changes_receiver)
            .collect();
        assert_eq!(
            mutating,
            [
                I::ArrayPush,
                I::ArrayPop,
                I::ArrayShift,
                I::ArrayUnshift,
                I::ArrayClear,
                I::ArraySwap,
                I::ArrayReverse,
                I::ArraySplice,
                I::ArraySort,
                I::ArraySortCmp,
                I::MapSet,
                I::MapDelete,
                I::MapClear,
                I::SetAdd,
                I::SetDelete,
                I::SetClear,
                I::TextwriterWrite,
                I::HttpHeadersSet,
            ]
        );
        assert!(info(I::ArrayPush).params[0].stored);
    }
}
