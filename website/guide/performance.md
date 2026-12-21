# Performance costs

Canoa gives the same result on TypeScript, Rust, Swift and Kotlin. A few costs come
with that rule and stay in 0.1. This page names each one, with its way out. The
figures are the measurements behind
[decision O13](../../spec/decisions/O-open-questions.md#o13--costs-that-stay-in-01);
the [tour](../../spec/language/tour.md#201-costs-of-01) gives the same list. The
benchmark workloads and their budgets are in [`benchmarks/`](../../benchmarks/), and
[STATUS.md](../../STATUS.md) records the latest local runs.

## See the copies

A value is copied where the program could observe a shared one. The compiler removes
every copy that no code can observe, and `canoa check --copies` lists the copies that
stay, each with its reason:

<!-- test: shell -->
```sh
mkdir copies && cd copies
```

<!-- test: write canoa.json -->
```json
{ "name": "copies", "src": "src", "main": "main.cn", "targets": { "ts": { "platform": "node" } } }
```

<!-- test: write src/main.cn -->
```canoa
type Page = { title: string, rows: string[] }

let cache: Page = { title: "home", rows: ["a", "b"] }

fn page(): Page {
  return cache
}

fn rowCount(): int {
  return cache.rows.length
}

export fn main() {
  print(page().rows.length)
  print(rowCount())
  let xs = [1, 2, 3]
  const ys = xs
  xs.push(4)
  print(ys)
  print(xs)
}
```

<!-- test: shell -->
```sh
canoa check --copies
```

<!-- test: stdout -->
```text
src/main.cn:6:10  copy  cannot-move  one Page  cache
    `cache` is module state

src/main.cn:17:14  copy  changes-while-viewed  a list of int  xs
    line 18 changes `xs` while `ys` lives

2 copies: cannot-move 1, changes-while-viewed 1
```

`page()` copies the whole page, because it returns a part of module state.
`rowCount()` reads the same state in place and copies nothing. `const ys = xs` copies,
because `xs` changes while `ys` is still used.

## The costs and their ways out

1. **A copy of a record or a collection is a deep copy.** The compiler removes the
   copies that no code observes. Way out: read `canoa check --copies` and change the
   code that forces a copy. Immutable record types, whose parts are shared, come in a
   later release (VAL11).
2. **The range checks of `int` make arithmetic kernels 1.3 to 2 times slower.** Each
   `+`, `-`, `*` and `**` on `int` traps on overflow. Way out: the fixed-width types
   `i8` to `u64` wrap and have no check (NUM3).

   <!-- test: run -->
   ```canoa
   export fn main() {
     let hash = u32(2166136261)
     for (const c of "canoa") {
       hash = (hash ^ u32(c.code)) * u32(16777619)
     }
     print(hash)
   }
   ```

   ```text
   300834061
   ```

3. **A value that native code passes to a `public` function is checked at every
   depth.** A read-only `int[]` parameter checks every element at each native call.
   Way out: a `float[]` parameter is never checked, and a fixed-width array such as
   `i32[]` is not checked on Rust, Swift and Kotlin
   ([the native boundary](native-boundary.md#values-from-native-code-are-checked)).
4. **A `public` function that stores an argument copies it.** A native caller keeps
   its own value, so the function cannot take it over. A second, owning entry of a
   function comes in a later release (VAL5).
5. **A function that returns a part of module state copies that part.** A cached page
   of 52.8 kB returned this way was 99 times slower in Rust. Way out: read the state
   where it is used, as `rowCount()` does above. Views of module state as results come
   in a later release (VAL11).
6. **A call of a function value costs 3.2 times a direct call in Rust.** Way out: in a
   hot loop, call a named `fn` in place of a lambda held in a variable.
7. **`Map` keeps insertion order, which costs 1.25 times in Rust.** The order is part
   of the result on every target. There is no unordered map in 0.1.
8. **`==` on two short equal strings costs 7 to 8 ns more on Swift.** Way out: in hot
   code, compare an enum or an `int` key.
9. **`i64` and `u64` are `bigint` in TypeScript, 2.8 to 65 times slower than
   `number`.** Way out: use `int` unless the value needs 64 bits.
10. **A loop over a string by index is quadratic,** because no target has a
    constant-time scalar index. Way out: `for (const c of s)` (STR2).
11. **`let user = users[0]; user.active = true` changes a copy,** and `users[0]` keeps
    its value. The hint W3 says so. Way out: `users[0].active = true`, or
    `for (&user of users)` (VAL9).

    <!-- test: hint CN3103 -->
    ```canoa
    type User = { name: string, active: bool = false }

    fn save(user: User) {
      print(user)
    }

    export fn main() {
      let users: User[] = [{ name: "Ana" }]
      users.push({ name: "Bob" })
      let user = users[0]
      user.active = true
      save(user)
      print(users[0].active)
    }
    ```

12. **A reference cycle through native objects (`extern type` values) is never freed
    on Rust and Swift.** Way out: host code breaks the cycle (TYP12). A weak reference
    to an `extern type` value comes in a later stage.
