# 29. Cookbook

Short answers to common tasks. Each recipe is a complete program: copy the functions, leave
`main` behind, and change what does not fit. All of them use only the prelude and `std:`
modules, so they give the same output on the four targets.

The standard library of Canoa 0.1 is small on purpose. When a recipe here is ten lines long,
that is the normal way to do it, and not a trick.

## Contents

**Text:** [slug](#slug) · [title case](#title-case) · [wrap text](#wrap-text) ·
[key=value](#parse-keyvalue) · [CSV](#parse-csv) · [money](#format-money) ·
[a table](#format-a-table) · [Roman numerals](#roman-numerals) ·
[versions](#compare-versions) · [edit distance](#edit-distance)

**Numbers:** [primes](#primes) · [greatest common divisor](#greatest-common-divisor) ·
[a random generator](#a-repeatable-random-generator) ·
[average and median](#average-and-median) · [split an amount](#split-an-amount)

**Arrays:** [group and count](#group-by-and-count-by) · [chunk, zip, windows](#chunk-zip-and-windows) ·
[unique](#unique) · [sort by two keys](#sort-by-two-keys) · [binary search](#binary-search) ·
[combinations](#combinations) · [matrix product](#matrix-product)

**Data structures:** [stack and queue](#stack-and-queue) · [priority queue](#priority-queue) ·
[LRU cache](#lru-cache) · [trie](#trie) · [undo](#undo-and-redo) · [index by id](#index-by-id)

**Graphs and grids:** [shortest path](#shortest-path) · [topological sort](#topological-sort) ·
[flood fill](#flood-fill)

**Patterns:** [memoize](#memoize) · [state machine](#state-machine) · [event log](#event-log) ·
[options with defaults](#options-with-defaults) · [pipeline](#pipeline-of-functions) ·
[all validation errors](#collect-all-validation-errors) ·
[settings from the environment](#settings-from-the-environment) ·
[JSON lines](#json-lines) · [files](#files)

**Async:** [retry](#retry-with-a-limit) · [load together](#load-many-and-keep-the-names) ·
[debounce](#debounce)

[Exercises](#exercises)

## Text

### Slug

A part of a URL from a title. Letters outside ASCII need a table, because the library has no
function that removes accents.

<!-- test: run -->
```canoa
const accents: Map<string, string> = Map([
  ["á", "a"],
  ["ã", "a"],
  ["ç", "c"],
  ["é", "e"],
  ["ö", "o"],
  ["ü", "u"],
])

fn slug(title: string): string {
  let words = [""]
  for (const c of title.toLowerCase().chars()) {
    const letter = accents.get(string(c)) ?? string(c)
    if (letter >= "a" && letter <= "z" || letter >= "0" && letter <= "9") {
      words[words.length - 1] += letter
    } else if (words.last() != "") {
      words.push("")
    }
  }
  return words.filter((word) => !word.isEmpty).join("-")
}

export fn main() {
  print(slug("  Hello, World!  "))
  print(slug("Canção nº 2: São João"))
}
```

```text
hello-world
cancao-n-2-sao-joao
```

### Title case

`at(0)` gives the first character as an optional, so an empty word needs no special case:

<!-- test: run -->
```canoa
const small: Set<string> = Set(["a", "and", "of", "the", "to"])

fn capitalize(word: string): string {
  const first = word.at(0) ?? return ""
  return string(first).toUpperCase() + word.slice(1)
}

fn titleCase(text: string): string {
  return text
    .toLowerCase()
    .split(" ")
    .map((word, i) => i > 0 && small.has(word) ? word : capitalize(word))
    .join(" ")
}

export fn main() {
  print(titleCase("the lord of THE rings"))
  print(titleCase("a tale  of two cities"))
}
```

```text
The Lord of the Rings
A Tale  of Two Cities
```

### Wrap text

Lines of at most `width` characters, broken between words:

<!-- test: run -->
```canoa
fn wrap(text: string, width: int): string[] {
  let lines: string[] = []
  let line = ""
  for (const word of text.split(" ").filter((word) => !word.isEmpty)) {
    if (!line.isEmpty && line.count() + 1 + word.count() > width) {
      lines.push(line)
      line = ""
    }
    line += line.isEmpty ? word : ` ${word}`
  }
  if (!line.isEmpty) {
    lines.push(line)
  }
  return lines
}

fn shorten(text: string, max: int): string {
  return text.count() <= max ? text : text.slice(0, max - 1).trimEnd() + "…"
}

export fn main() {
  for (const line of wrap("A canoe is a light and narrow boat with pointed ends", 20)) {
    print(line)
  }
  print(shorten("A canoe is a light boat", 12))
}
```

```text
A canoe is a light
and narrow boat with
pointed ends
A canoe is…
```

### Parse key=value

`splitOnce` cuts at the first separator only, so a value may contain `=`:

<!-- test: run -->
```canoa
fn parseConfig(text: string): Result<Map<string, string>, string> {
  let values = Map<string, string>()
  for (const [i, raw] of text.lines().entries()) {
    const line = raw.trim()
    if (line.isEmpty || line.startsWith("#")) {
      continue
    }
    const [key, value] = line.splitOnce("=") ?? return .Err(`line ${i + 1}: no "=" in "${line}"`)
    values.set(key.trim(), value.trim())
  }
  return .Ok(values)
}

export fn main() {
  print(parseConfig("# server\nport = 8080\nquery = a=1&b=2\n"))
  print(parseConfig("port = 8080\nname"))
}
```

```text
Ok(Map { "port": "8080", "query": "a=1&b=2" })
Err("line 2: no \"=\" in \"name\"")
```

### Parse CSV

A cell in quotes may contain commas, line breaks and `""` for one quote. The parser reads one
character at a time and remembers if it is inside quotes:

<!-- test: run -->
```canoa
fn parseCsv(text: string): string[][] {
  let rows: string[][] = []
  let row: string[] = []
  let cell = ""
  let quoted = false
  const chars = text.chars()
  let i = 0
  while (i < chars.length) {
    const c = chars[i]
    if (quoted && c == '"' && chars.at(i + 1) == '"') {
      cell += "\""
      i += 1
    } else if (c == '"') {
      quoted = !quoted
    } else if (c == ',' && !quoted) {
      row.push(cell)
      cell = ""
    } else if (c == '\n' && !quoted) {
      row.push(cell)
      rows.push(row)
      row = []
      cell = ""
    } else {
      cell += string(c)
    }
    i += 1
  }
  if (!cell.isEmpty || row.length > 0) {
    row.push(cell)
    rows.push(row)
  }
  return rows
}

fn toCsv(rows: string[][]): string {
  return rows
    .map((row) => row.map((cell) => `"${cell.replaceAll("\"", "\"\"")}"`).join(",") + "\n")
    .join("")
}

export fn main() {
  const rows = parseCsv("name,note\nrope,\"10 m, \"\"blue\"\"\"\noil,\n")
  for (const row of rows) {
    print(row)
  }
  print(parseCsv(toCsv(rows)) == rows)
}
```

```text
["name", "note"]
["rope", "10 m, \"blue\""]
["oil", ""]
true
```

For files with `\r\n`, call `text.replaceAll("\r\n", "\n")` first.

### Format money

Keep money in whole cents, as an `int`. A `float` cannot hold 0.10 exactly, and a sum of many
prices shows it.

<!-- test: run -->
```canoa
fn thousands(n: int): string {
  const digits = string(n)
  const head = digits.count() % 3
  let groups: string[] = head > 0 ? [digits.slice(0, head)] : []
  for (const start of (head..<digits.count()).step(3)) {
    groups.push(digits.slice(start, start + 3))
  }
  return groups.join(",")
}

fn money(cents: int): string {
  const amount = Math.abs(cents)
  const fraction = string(amount % 100).padStart(2, "0")
  return `${cents < 0 ? "-" : ""}$${thousands(amount.div(100))}.${fraction}`
}

export fn main() {
  for (const cents of [5, 1999, 123456789, -250000]) {
    print(money(cents))
  }
}
```

```text
$0.05
$19.99
$1,234,567.89
-$2,500.00
```

### Format a table

Find the width of each column first, then pad:

<!-- test: run -->
```canoa
fn table(rows: string[][]): string {
  const columns = rows.map((row) => row.length).max() ?? 0
  const widths = Array
    .filled(columns, 0)
    .map((_, i) => rows.map((row) => row.at(i)?.count() ?? 0).max() ?? 0)
  return rows
    .map((row) => row.map((cell, i) => cell.padEnd(widths[i])).join("  ").trimEnd())
    .join("\n")
}

export fn main() {
  print(table([["item", "count", "place"], ["rope", "12", "shelf"], ["paddle", "3", "wall"]]))
}
```

```text
item    count  place
rope    12     shelf
paddle  3      wall
```

Use `padStart` for a column of numbers.

### Roman numerals

<!-- test: run -->
```canoa
const steps: [int, string][] = [
  [1000, "M"],
  [900, "CM"],
  [500, "D"],
  [400, "CD"],
  [100, "C"],
  [90, "XC"],
  [50, "L"],
  [40, "XL"],
  [10, "X"],
  [9, "IX"],
  [5, "V"],
  [4, "IV"],
  [1, "I"],
]

fn toRoman(n: int): string {
  let rest = n
  let text = ""
  for (const [value, sign] of steps) {
    text += sign.repeat(rest.div(value))
    rest %= value
  }
  return text
}

fn fromRoman(text: string): int? {
  let rest = text
  let sum = 0
  for (const [value, sign] of steps) {
    while (rest.startsWith(sign)) {
      sum += value
      rest = rest.slice(sign.count())
    }
  }
  // "IIII" or "IM" would give a sum too. Writing it back shows that it is not the right form.
  return rest.isEmpty && toRoman(sum) == text ? sum : null
}

export fn main() {
  print([4, 1994, 2026].map(toRoman))
  print(["MCMXCIV", "IIII", "hello"].map(fromRoman))
}
```

```text
["IV", "MCMXCIV", "MMXXVI"]
[1994, null, null]
```

### Compare versions

As text, `"1.10"` is less than `"1.9"`. As a list of numbers it is not, because arrays compare
from the first element to the last:

<!-- test: run -->
```canoa
fn parts(version: string): int[] {
  return version.split(".").map((part) => int.parse(part) ?? 0)
}

fn compareVersions(a: string, b: string): int {
  return compare(parts(a), parts(b))
}

export fn main() {
  print("1.10" < "1.9")
  print(compareVersions("1.10", "1.9") > 0)
  print(["2.0", "1.10.1", "1.9", "1.10"].toSorted(compareVersions))
}
```

```text
true
true
["1.9", "1.10", "1.10.1", "2.0"]
```

### Edit distance

How many characters must change to turn one word into another. It answers "did you mean...?":

<!-- test: run -->
```canoa
fn distance(a: string, b: string): int {
  const right = b.chars()
  let row = Array.filled(right.length + 1, 0).map((_, i) => i)
  for (const [i, left] of a.chars().entries()) {
    let next = [i + 1]
    for (const [j, c] of right.entries()) {
      const replace = row[j] + (left == c ? 0 : 1)
      next.push(Math.min(replace, row[j + 1] + 1, next[j] + 1))
    }
    row = next
  }
  return row[right.length]
}

fn suggest(word: string, known: string[]): string? {
  return known
    .filter((candidate) => distance(word, candidate) <= 2)
    .toSorted((a, b) => distance(word, a) - distance(word, b))
    .first()
}

export fn main() {
  print(distance("kitten", "sitting"))
  print(suggest("biuld", ["check", "build", "run"]))
  print(suggest("deploy", ["check", "build", "run"]))
}
```

```text
3
build
null
```

## Numbers

### Primes

The sieve crosses out the multiples of each prime:

<!-- test: run -->
```canoa
fn primesUpTo(limit: int): int[] {
  let isPrime = Array.filled(limit + 1, true)
  let primes: int[] = []
  for (const n of 2..=limit) {
    if (isPrime[n]) {
      primes.push(n)
      for (const multiple of (n * n..=limit).step(n)) {
        isPrime[multiple] = false
      }
    }
  }
  return primes
}

fn factors(n: int): int[] {
  let rest = n
  let found: int[] = []
  let divisor = 2
  while (divisor * divisor <= rest) {
    while (rest % divisor == 0) {
      found.push(divisor)
      rest = rest.div(divisor)
    }
    divisor += 1
  }
  return rest > 1 ? [...found, rest] : found
}

export fn main() {
  print(primesUpTo(40))
  print(primesUpTo(100000).length)
  print(factors(9360))
}
```

```text
[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]
9592
[2, 2, 2, 2, 3, 3, 5, 13]
```

### Greatest common divisor

<!-- test: run -->
```canoa
fn gcd(a: int, b: int): int {
  return b == 0 ? Math.abs(a) : gcd(b, a % b)
}

fn lcm(a: int, b: int): int {
  return a == 0 || b == 0 ? 0 : Math.abs(a.div(gcd(a, b)) * b)
}

fn ratio(width: int, height: int): string {
  const common = gcd(width, height)
  return `${width.div(common)}:${height.div(common)}`
}

export fn main() {
  print(gcd(84, 36))
  print([4, 6, 10].reduce(lcm, 1))
  print(ratio(1920, 1080))
}
```

```text
12
60
16:9
```

### A repeatable random generator

Canoa 0.1 has no `Math.random()`. A generator that starts from a number of your choice is ten
lines, and it gives the same sequence on each run and on each target. That is what you want
in a test or a simulation. This one is xorshift with 32 bits; the operators on `u32` drop the
bits that do not fit:

<!-- test: run -->
```canoa
type Random = { state: u32 }

fn random(seed: u32): Random {
  // Zero would stay zero for ever.
  const mixed = seed ^ 0x9e3779b9
  return { state: mixed == 0 ? 1 : mixed }
}

impl Random {
  fn next(&self): u32 {
    let x = self.state
    x ^= x << 13
    x ^= x >> 17
    x ^= x << 5
    self.state = x
    return x
  }

  // A whole number from 0 to limit - 1.
  fn below(&self, limit: int): int {
    return int(self.next()) % limit
  }

  // A number from 0 to 1, without 1.
  fn fraction(&self): float {
    return float(self.next()) / 4294967296
  }

  fn pick<T>(&self, xs: T[]): T {
    return xs[self.below(xs.length)]
  }

  fn shuffle<T>(&self, &xs: T[]) {
    for (const i of (1..<xs.length).reversed()) {
      xs.swap(i, self.below(i + 1))
    }
  }
}

export fn main() {
  let dice = random(2026)
  let rolls: int[] = []
  for (const _ of 0..<10) {
    rolls.push(dice.below(6) + 1)
  }
  print(rolls)
  print(dice.fraction().toFixed(4))
  let cards = ["A", "K", "Q", "J"]
  dice.shuffle(&cards)
  print(cards)
  print(dice.pick(["left", "right"]))
  print(dice)
}
```

```text
[4, 6, 1, 1, 1, 4, 4, 2, 5, 5]
0.4792
["K", "Q", "J", "A"]
right
{ state: 3369460609 }
```

- The record is the whole state. Store it, and the sequence goes on later at the same place.
  Without the last line, the call of `pick` would be the error
  [CN3007](../errors/CN3007.md): it changes `dice`, and nobody reads `dice` after it. In a real
  program the generator is a field of the game or the simulation, and this does not come up.
- For another sequence on each run, use the clock as the seed:
  `random(u32.wrap(time.now()))` with `std:time`.
- Never use it for a password, a token or a key: anyone who sees a few numbers can compute the
  rest. Call the secure generator of the target ([chapter 24](24-calling-native-code.md)).

### Average and median

An empty list has no average, so the result is optional:

<!-- test: run -->
```canoa
fn sum(xs: float[]): float {
  return xs.reduce((total, x) => total + x, 0.0)
}

fn average(xs: float[]): float? {
  return xs.length == 0 ? null : sum(xs) / float(xs.length)
}

fn median(xs: float[]): float? {
  const sorted = xs.toSorted()
  const middle = sorted.length.div(2)
  if (sorted.length % 2 == 1) {
    return sorted[middle]
  }
  return average(sorted.slice(Math.max(0, middle - 1), middle + 1))
}

export fn main() {
  const times = [12.5, 11.0, 95.0, 12.0]
  print(average(times))
  print(median(times))
  print(median([]))
}
```

```text
32.625
12.25
null
```

### Split an amount

10 divided by 3 leaves 1. Give the rest to the first ones, and no cent gets lost:

<!-- test: run -->
```canoa
fn split(cents: int, people: int): int[] {
  const rest = cents % people
  return Array.filled(people, cents.div(people)).map((share, i) => i < rest ? share + 1 : share)
}

export fn main() {
  const shares = split(1000, 3)
  print(shares)
  print(shares.reduce((sum, share) => sum + share, 0))
}
```

```text
[334, 333, 333]
1000
```

## Arrays

### Group by and count by

<!-- test: run -->
```canoa
type Order = { city: string, cents: int }

fn groupBy<T, K extends Hashable>(xs: T[], key: (value: T) => K): Map<K, T[]> {
  let groups = Map<K, T[]>()
  for (const x of xs) {
    const k = key(x)
    groups.set(k, [...groups.get(k) ?? [], x])
  }
  return groups
}

fn countBy<T, K extends Hashable>(xs: T[], key: (value: T) => K): Map<K, int> {
  let counts = Map<K, int>()
  for (const x of xs) {
    const k = key(x)
    counts.set(k, (counts.get(k) ?? 0) + 1)
  }
  return counts
}

export fn main() {
  const orders: Order[] = [
    { city: "Recife", cents: 500 },
    { city: "Natal", cents: 900 },
    { city: "Recife", cents: 250 },
  ]
  for (const [city, group] of groupBy(orders, (order) => order.city).entries()) {
    print(`${city}: ${group.reduce((sum, order) => sum + order.cents, 0)}`)
  }
  print(countBy("banana".chars(), (c) => c))
  const words = countBy("a rose is a rose".split(" "), (word) => word)
  print(words.entries().toSorted((a, b) => b[1] - a[1]).slice(0, 2))
}
```

```text
Recife: 750
Natal: 900
Map { "b": 1, "a": 3, "n": 2 }
[["a", 2], ["rose", 2]]
```

A map keeps the order in which the keys arrived.

### Chunk, zip and windows

<!-- test: run -->
```canoa
fn chunk<T>(xs: T[], size: int): T[][] {
  let chunks: T[][] = []
  for (const start of (0..<xs.length).step(size)) {
    chunks.push(xs.slice(start, start + size))
  }
  return chunks
}

fn zip<A, B>(xs: A[], ys: B[]): [A, B][] {
  return xs.slice(0, ys.length).map((x, i) => [x, ys[i]])
}

fn windows<T>(xs: T[], size: int): T[][] {
  return Array.filled(Math.max(0, xs.length - size + 1), 0).map((_, i) => xs.slice(i, i + size))
}

export fn main() {
  print(chunk([1, 2, 3, 4, 5], 2))
  print(zip(["a", "b", "c"], [1, 2]))
  print(Map(zip(["x", "y"], [10, 20])))
  print(windows([3, 5, 4, 9], 2).map((pair) => pair[1] - pair[0]))
}
```

```text
[[1, 2], [3, 4], [5]]
[["a", 1], ["b", 2]]
Map { "x": 10, "y": 20 }
[2, -1, 5]
```

### Unique

A `Set` keeps the first of each value. A record cannot be in a `Set`, so take a key from it:

<!-- test: run -->
```canoa
type User = { id: int, name: string }

fn uniqueBy<T, K extends Hashable>(xs: T[], key: (value: T) => K): T[] {
  let seen = Set<K>()
  return xs.filter((x) => {
    const k = key(x)
    const isNew = !seen.has(k)
    seen.add(k)
    return isNew
  })
}

export fn main() {
  print(Set([3, 1, 3, 2, 1]).values())
  const users: User[] = [{ id: 1, name: "Ana" }, { id: 2, name: "Bo" }, { id: 1, name: "Ana M." }]
  print(uniqueBy(users, (user) => user.id).map((user) => user.name))
}
```

```text
[3, 1, 2]
["Ana", "Bo"]
```

### Sort by two keys

`compare` gives a negative number, zero or a positive number. Take the second key when the
first gives zero:

<!-- test: run -->
```canoa
type Player = { name: string, score: int }

fn byScoreThenName(a: Player, b: Player): int {
  const score = compare(b.score, a.score)
  return score != 0 ? score : compare(a.name, b.name)
}

export fn main() {
  let players: Player[] = [
    { name: "Bo", score: 7 },
    { name: "Eva", score: 9 },
    { name: "Ana", score: 7 },
  ]
  print(players.toSorted(byScoreThenName).map((player) => player.name))
  // A tuple compares its parts in order, so one key can hold both.
  players.sortBy((player) => [-player.score, player.name])
  print(players.map((player) => `${player.score} ${player.name}`))
}
```

```text
["Eva", "Ana", "Bo"]
["9 Eva", "7 Ana", "7 Bo"]
```

The order of `compare(b, a)` is descending. The sort is stable: equal elements keep their
places.

### Binary search

In a sorted list, find the place of a value in a few steps. The function gives the first
position whose value is not smaller, so it also says where to insert:

<!-- test: run -->
```canoa
fn lowerBound<T extends Comparable>(sorted: T[], wanted: T): int {
  let low = 0
  let high = sorted.length
  while (low < high) {
    const middle = (low + high).div(2)
    if (sorted[middle] < wanted) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return low
}

fn insertSorted<T extends Comparable>(&sorted: T[], value: T) {
  sorted.splice(lowerBound(sorted, value), 0, value)
}

export fn main() {
  let years = [1990, 2001, 2001, 2015]
  print(lowerBound(years, 2001))
  print(lowerBound(years, 2020))
  insertSorted(&years, 2008)
  print(years)
}
```

```text
1
4
[1990, 2001, 2001, 2008, 2015]
```

### Combinations

A recursive function that takes the first element or leaves it out:

<!-- test: run -->
```canoa
fn combinations<T>(xs: T[], size: int): T[][] {
  if (size == 0) {
    return [[]]
  }
  if (xs.length < size) {
    return []
  }
  const rest = xs.slice(1)
  const withFirst = combinations(rest, size - 1).map((tail) => [xs[0], ...tail])
  return [...withFirst, ...combinations(rest, size)]
}

fn permutations<T>(xs: T[]): T[][] {
  if (xs.length == 0) {
    return [[]]
  }
  return xs.flatMap((x, i) => {
    const others = [...xs.slice(0, i), ...xs.slice(i + 1)]
    return permutations(others).map((tail) => [x, ...tail])
  })
}

export fn main() {
  print(combinations(["a", "b", "c", "d"], 2).map((pair) => pair.join("")))
  print(permutations([1, 2, 3]).length)
  print(permutations([1, 2, 3]).last())
}
```

```text
["ab", "ac", "ad", "bc", "bd", "cd"]
6
[3, 2, 1]
```

### Matrix product

<!-- test: run -->
```canoa
fn multiply(a: float[][], b: float[][]): float[][] {
  assert(a.every((row) => row.length == b.length), "the sizes do not match")
  let product: float[][] = []
  for (const row of a) {
    let sums = Array.filled(b[0].length, 0.0)
    for (const [k, factor] of row.entries()) {
      for (const [j, value] of b[k].entries()) {
        sums[j] += factor * value
      }
    }
    product.push(sums)
  }
  return product
}

fn transpose(m: float[][]): float[][] {
  return m[0].map((_, j) => m.map((row) => row[j]))
}

export fn main() {
  const a = [[1.0, 2.0], [3.0, 4.0]]
  const b = [[0.0, 1.0], [1.0, 0.5]]
  print(multiply(a, b))
  print(transpose([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]))
}
```

```text
[[2, 2], [4, 5]]
[[1, 4], [2, 5], [3, 6]]
```

For large matrices, one `float[]` with `y * width + x` as the position is faster than an array
of arrays.

## Data structures

### Stack and queue

An array is a stack: `push` and `pop` work at the end. For a queue, `shift` moves all the
elements that remain. That is fine for a few hundred. For more, move a position instead:

<!-- test: run -->
```canoa
type Queue<T> = { items: T[], head: int = 0 }

impl Queue<T> {
  fn size(self): int {
    return self.items.length - self.head
  }

  fn push(&self, item: T) {
    self.items.push(item)
  }

  fn take(&self): T? {
    if (self.head == self.items.length) {
      return null
    }
    const item = self.items[self.head]
    self.head += 1
    // Now and then, drop the part that was read.
    if (self.head > 32 && self.head * 2 > self.items.length) {
      self.items.splice(0, self.head)
      self.head = 0
    }
    return item
  }
}

fn balanced(text: string): bool {
  let open: char[] = []
  for (const c of text.chars()) {
    match (c) {
      '(' | '[' => open.push(c),
      ')' => {
        if (open.pop() != '(') {
          return false
        }
      }
      ']' => {
        if (open.pop() != '[') {
          return false
        }
      }
      _ => {}
    }
  }
  return open.length == 0
}

export fn main() {
  print([balanced("f(a[1])"), balanced("(]")])
  let queue: Queue<int> = { items: [] }
  for (const n of 1..=100) {
    queue.push(n)
  }
  let sum = 0
  while (queue.size() > 1) {
    sum += queue.take() ?? 0
  }
  print([sum, queue.take() ?? 0, queue.items.length])
}
```

```text
[true, false]
[4950, 100, 16]
```

### Priority queue

A binary heap gives the smallest element first. The parent of position `i` is `(i - 1) / 2`,
and it is never larger than its children:

<!-- test: run -->
```canoa
type Heap<T> = { items: T[], before: (a: T, b: T) => bool }

fn heap<T>(before: (a: T, b: T) => bool): Heap<T> {
  return { items: [], before }
}

impl Heap<T> {
  fn push(&self, item: T) {
    self.items.push(item)
    let i = self.items.length - 1
    while (i > 0) {
      const parent = (i - 1).div(2)
      if (!self.before(self.items[i], self.items[parent])) {
        return
      }
      self.items.swap(i, parent)
      i = parent
    }
  }

  fn pop(&self): T? {
    if (self.items.length == 0) {
      return null
    }
    self.items.swap(0, self.items.length - 1)
    const top = self.items.pop()
    let i = 0
    while (true) {
      let first = i
      for (const child of [2 * i + 1, 2 * i + 2]) {
        if (child < self.items.length && self.before(self.items[child], self.items[first])) {
          first = child
        }
      }
      if (first == i) {
        return top
      }
      self.items.swap(i, first)
      i = first
    }
  }
}

type Job = { name: string, urgency: int }

export fn main() {
  let jobs = heap<Job>((a, b) => a.urgency > b.urgency)
  jobs.push({ name: "sweep", urgency: 1 })
  jobs.push({ name: "stop the leak", urgency: 9 })
  jobs.push({ name: "paint", urgency: 3 })
  while (jobs.items.length > 0) {
    print(jobs.pop()?.name)
  }
}
```

```text
stop the leak
paint
sweep
```

### LRU cache

A cache with a limit forgets what nobody used for the longest time. A `Map` keeps the order of
insertion, so "delete and set again" moves a key to the end:

<!-- test: run -->
```canoa
type Cache<K extends Hashable, V> = { limit: int, stored: Map<K, V> }

impl Cache<K, V> {
  fn get(&self, key: K): V? {
    const value = self.stored.get(key) ?? return null
    self.set(key, value)
    return value
  }

  fn set(&self, key: K, value: V) {
    self.stored.delete(key)
    self.stored.set(key, value)
    if (self.stored.size > self.limit) {
      self.stored.delete(self.stored.keys()[0])
    }
  }
}

export fn main() {
  let pages: Cache<string, int> = { limit: 2, stored: Map() }
  pages.set("home", 1)
  pages.set("about", 2)
  print(pages.get("home"))
  pages.set("help", 3)
  print(pages.stored)
}
```

```text
1
Map { "home": 1, "help": 3 }
```

`keys()` builds a list of all keys, so this form is for a cache of some hundred entries.

### Trie

A tree with one character on each branch finds all words that start with a text:

<!-- test: run -->
```canoa
type Node = { isWord: bool = false, next: Map<char, Node> = Map() }

fn insert(&node: Node, chars: char[], at: int = 0) {
  if (at == chars.length) {
    node.isWord = true
    return
  }
  let child: Node = node.next.get(chars[at]) ?? {}
  insert(&child, chars, at + 1)
  node.next.set(chars[at], child)
}

fn collect(node: Node, word: string): string[] {
  const deeper = node.next.entries().flatMap(([c, child]) => collect(child, word + string(c)))
  return node.isWord ? [word, ...deeper] : deeper
}

fn startingWith(root: Node, prefix: string): string[] {
  let node = root
  for (const c of prefix.chars()) {
    node = node.next.get(c) ?? return []
  }
  return collect(node, prefix)
}

export fn main() {
  let root: Node = {}
  for (const word of ["can", "canoe", "canoa", "cat", "dog"]) {
    insert(&root, word.chars())
  }
  print(startingWith(root, "can"))
  print(startingWith(root, "x"))
}
```

```text
["can", "canoe", "canoa"]
[]
```

### Undo and redo

A value cannot change behind your back, so the history is a list of old values. Each step stores
a complete copy. For a large document, store the edits instead, as the [event log](#event-log)
does:

<!-- test: run -->
```canoa
type History<T> = { past: T[] = [], now: T, future: T[] = [] }

impl History<T> {
  fn change(&self, next: T) {
    self.past.push(self.now)
    self.now = next
    self.future.clear()
  }

  fn undo(&self): bool {
    if (self.past.length == 0) {
      return false
    }
    self.future.push(self.now)
    self.now = self.past.splice(-1)[0]
    return true
  }
}

export fn main() {
  let text: History<string> = { now: "" }
  text.change("a")
  text.change("ab")
  print(text.undo())
  print(text.now)
}
```

```text
true
a
```

### Index by id

Do not search a list again and again. Build a map one time:

<!-- test: run -->
```canoa
type User = { id: int, name: string }

type Post = { author: int, title: string }

fn indexBy<T, K extends Hashable>(xs: T[], key: (value: T) => K): Map<K, T> {
  return Map(xs.map((x) => [key(x), x]))
}

export fn main() {
  const users: User[] = [{ id: 7, name: "Ana" }, { id: 9, name: "Bo" }]
  const posts: Post[] = [{ author: 9, title: "Rivers" }, { author: 5, title: "Lakes" }]
  const byId = indexBy(users, (user) => user.id)
  for (const post of posts) {
    print(`${post.title} by ${byId.get(post.author)?.name ?? "somebody"}`)
  }
}
```

```text
Rivers by Bo
Lakes by somebody
```

## Graphs and grids

### Shortest path

When every step costs the same, search in rings: first all places at distance 1, then all at
distance 2. The map `from` remembers how each place was reached:

<!-- test: run -->
```canoa
type Graph = Map<string, string[]>

fn shortest(graph: Graph, start: string, goal: string): string[]? {
  let from = Map([[start, start]])
  let ring = [start]
  while (ring.length > 0 && !from.has(goal)) {
    let next: string[] = []
    for (const place of ring) {
      for (const neighbor of graph.get(place) ?? []) {
        if (!from.has(neighbor)) {
          from.set(neighbor, place)
          next.push(neighbor)
        }
      }
    }
    ring = next
  }
  let path = [goal]
  while (path[path.length - 1] != start) {
    path.push(from.get(path[path.length - 1]) ?? return null)
  }
  return path.toReversed()
}

export fn main() {
  const graph: Graph = Map([
    ["port", ["island", "beach"]],
    ["beach", ["village"]],
    ["island", ["cave"]],
    ["village", ["cave", "tower"]],
  ])
  print(shortest(graph, "port", "tower"))
  print(shortest(graph, "tower", "port"))
}
```

```text
["port", "beach", "village", "tower"]
null
```

When the steps have different costs, use the algorithm of Dijkstra: always go on from the
nearest place that is not finished. For a graph with some hundred places a loop finds the
nearest one. For a large graph, take the [priority queue](#priority-queue).

<!-- test: run -->
```canoa
type Road = { to: string, km: int }

type Trip = { km: int, path: string[] }

fn nearest(trips: Map<string, Trip>, done: Set<string>): string? {
  let best: string? = null
  let km = int.MAX
  for (const [place, trip] of trips.entries()) {
    if (!done.has(place) && trip.km < km) {
      best = place
      km = trip.km
    }
  }
  return best
}

fn route(roads: Map<string, Road[]>, start: string, goal: string): Trip? {
  let trips: Map<string, Trip> = Map([[start, { km: 0, path: [start] }]])
  let done = Set<string>()
  while (true) {
    const place = nearest(trips, done) ?? return null
    const trip = trips.get(place) ?? return null
    if (place == goal) {
      return trip
    }
    done.add(place)
    for (const { to, km } of roads.get(place) ?? []) {
      const total = trip.km + km
      if (total < (trips.get(to)?.km ?? int.MAX)) {
        trips.set(to, { km: total, path: [...trip.path, to] })
      }
    }
  }
}

export fn main() {
  const roads: Map<string, Road[]> = Map([
    ["port", [{ to: "village", km: 9 }, { to: "beach", km: 2 }]],
    ["beach", [{ to: "village", km: 4 }, { to: "tower", km: 12 }]],
    ["village", [{ to: "tower", km: 3 }]],
  ])
  print(route(roads, "port", "tower"))
  print(route(roads, "tower", "port"))
}
```

```text
{ km: 9, path: ["port", "beach", "village", "tower"] }
null
```

### Topological sort

An order in which each task comes after the tasks that it needs. When no task is ready and
some are left, they wait for each other:

<!-- test: run -->
```canoa
fn order(needs: Map<string, string[]>): Result<string[], string> {
  let done: string[] = []
  let left = needs.keys()
  while (left.length > 0) {
    const ready = left.filter(
      (task) => (needs.get(task) ?? []).every((need) => done.includes(need)),
    )
    if (ready.length == 0) {
      return .Err(`a circle in ${left.join(", ")}`)
    }
    done.push(...ready)
    left = left.filter((task) => !ready.includes(task))
  }
  return .Ok(done)
}

export fn main() {
  print(
    order(
      Map([["launch", ["paint", "test"]], ["paint", ["build"]], ["test", ["build"]], ["build", []]]),
    ),
  )
  print(order(Map([["egg", ["hen"]], ["hen", ["egg"]]])))
}
```

```text
Ok(["build", "paint", "test", "launch"])
Err("a circle in egg, hen")
```

### Flood fill

The area around a point with the same color. A list of open points replaces the recursion, so a
large area cannot use up the stack:

<!-- test: run -->
```canoa
fn fill(&rows: string[][], x: int, y: int, color: string): int {
  const old = rows[y][x]
  if (old == color) {
    return 0
  }
  let open: [int, int][] = [[x, y]]
  let count = 0
  while (true) {
    const [px, py] = open.pop() ?? return count
    if (rows.at(py)?.at(px) != old || px < 0 || py < 0) {
      continue
    }
    rows[py][px] = color
    count += 1
    open.push([px + 1, py], [px - 1, py], [px, py + 1], [px, py - 1])
  }
}

export fn main() {
  let map = ["..#..", ".##..", "#...."].map((row) => row.chars().map((c) => string(c)))
  print(fill(&map, 4, 0, "~"))
  print(map.map((row) => row.join("")).join("\n"))
}
```

```text
8
..#~~
.##~~
#~~~~
```

## Patterns

### Memoize

Keep the results of a slow function. A closure can hold the map
([chapter 21](21-state-and-closures.md)):

<!-- test: run -->
```canoa
fn memoize<K extends Hashable, V>(compute: (key: K) => V): (key: K) => V {
  let known = Map<K, V[]>()
  return (key) => {
    const found = known.get(key) ?? [compute(key)]
    known.set(key, found)
    return found[0]
  }
}

export fn main() {
  let calls = 0
  const square = memoize((n: int) => {
    calls += 1
    return n * n
  })
  print([square(4), square(5), square(4)])
  print(calls)
}
```

```text
[16, 25, 16]
2
```

Each value stands in a list of one. `V` may be an optional type itself, and then a `null` from
`get` could mean "not known yet" or "known to be null". The compiler asks for this difference
with the error [CN2112](../errors/CN2112.md).

### State machine

The state is an enum with the data that belongs to it. The function `next` is the whole
machine, and an event that does not fit leaves the state as it is:

<!-- test: run -->
```canoa
enum Player { Stopped, Playing(song: string, second: int), Paused(song: string, second: int) }

enum Event { Play(song: string), Pause, Resume, Tick, Stop }

fn next(player: Player, event: Event): Player {
  return match ([player, event]) {
    [_, .Play(song)] => .Playing(song, 0),
    [.Playing(song, second), .Pause] => .Paused(song, second),
    [.Paused(song, second), .Resume] => .Playing(song, second),
    [.Playing(song, second), .Tick] => .Playing(song, second + 1),
    [_, .Stop] => .Stopped,
    _ => player,
  }
}

export fn main() {
  const events: Event[] = [.Tick, .Play("River"), .Tick, .Pause, .Tick, .Resume, .Tick]
  print(events.reduce(next, Player.Stopped))
}
```

```text
Playing("River", 2)
```

### Event log

Store what happened and compute the present. The log answers questions that nobody asked when
the program was written:

<!-- test: run -->
```canoa
enum Entry { Opened(owner: string), Deposited(cents: int), Withdrawn(cents: int) }

type Account = { owner: string = "", cents: int = 0, lowest: int = 0 }

fn apply(account: Account, entry: Entry): Account {
  match (entry) {
    .Opened(owner) => {
      return { ...account, owner }
    }
    .Deposited(cents) => {
      return { ...account, cents: account.cents + cents }
    }
    .Withdrawn(cents) => {
      const left = account.cents - cents
      return { ...account, cents: left, lowest: Math.min(account.lowest, left) }
    }
  }
}

fn replay(log: Entry[]): Account {
  const empty: Account = {}
  return log.reduce(apply, empty)
}

export fn main() {
  const log: Entry[] = [.Opened("Ana"), .Deposited(500), .Withdrawn(800), .Deposited(1000)]
  print(replay(log))
  print(replay(log.slice(0, 2)).cents)
}
```

```text
{ owner: "Ana", cents: 700, lowest: -300 }
500
```

An enum with payload has a JSON form, so `json.encode(log)` stores it
([chapter 16](16-json.md)).

### Options with defaults

TypeScript code uses a builder or a destructured object. In Canoa the record has the defaults,
and the spread changes some fields:

<!-- test: run -->
```canoa
type Style = { color: string = "black", size: int = 12, bold: bool = false, font?: string }

fn text(content: string, style: Style = {}): string {
  const weight = style.bold ? "bold " : ""
  return `${weight}${style.size}px ${style.font ?? "sans"} ${style.color}: ${content}`
}

export fn main() {
  const heading: Style = { size: 24, bold: true }
  print(text("hello"))
  print(text("Hello", heading))
  print(text("Hello", { ...heading, color: "blue" }))
}
```

```text
12px sans black: hello
bold 24px sans black: Hello
bold 24px sans blue: Hello
```

### Pipeline of functions

Steps with the same type are data: a list that you can build, extend and test.

<!-- test: run -->
```canoa
type Step = (text: string) => string

fn pipeline(steps: Step[]): Step {
  return (text) => steps.reduce((value, step) => step(value), text)
}

export fn main() {
  const clean = pipeline([
    (text) => text.trim(),
    (text) => text.toLowerCase(),
    (text) => text.replaceAll("  ", " "),
  ])
  print(clean("  Hello  THERE "))
}
```

```text
hello there
```

When the type changes from step to step, plain calls or methods in a chain are clearer.

### Collect all validation errors

`try` stops at the first error. A form wants all of them, so collect them in a list and build
the result at the end:

<!-- test: run -->
```canoa
type Form = { name: string, email: string, age: string }

type User = { name: string, email: string, age: int }

type Problem = { field: string, message: string }

fn validate(form: Form): Result<User, Problem[]> {
  let problems: Problem[] = []
  const name = form.name.trim()
  if (name.isEmpty) {
    problems.push({ field: "name", message: "is missing" })
  }
  if (!form.email.includes("@")) {
    problems.push({ field: "email", message: "needs an @" })
  }
  const age = int.parse(form.age) ?? -1
  if (age < 0 || age > 150) {
    problems.push({ field: "age", message: "is not an age" })
  }
  return problems.length == 0 ? .Ok({ name, email: form.email, age }) : .Err(problems)
}

export fn main() {
  print(validate({ name: "Ana", email: "ana@example.com", age: "31" }))
  match (validate({ name: " ", email: "ana", age: "x" })) {
    .Ok(user) => print(user),
    .Err(problems) => {
      for (const { field, message } of problems) {
        print(`${field} ${message}`)
      }
    }
  }
}
```

```text
Ok({ name: "Ana", email: "ana@example.com", age: 31 })
name is missing
email needs an @
age is not an age
```

### Settings from the environment

Read everything once, at the start, and stop with a clear message:

<!-- test: run -->
```canoa
import * as env from "std:env"

type Settings = { port: int, name: string, debug: bool }

fn readPort(text: string?): Result<int, string> {
  const port = int.parse(text ?? "8080") ?? 0
  return port >= 1 && port <= 65535 ? .Ok(port) : .Err(`"${text}" is not a port`)
}

fn load(read: (name: string) => string?): Result<Settings, string> {
  return .Ok({
    port: try readPort(read("COOKBOOK_PORT")),
    name: read("COOKBOOK_NAME") ?? "canoa",
    debug: read("COOKBOOK_DEBUG") == "1",
  })
}

export fn main() {
  print(load((name) => env.get(name)))
  const fake = Map([["COOKBOOK_PORT", "80x"]])
  print(load((name) => fake.get(name)))
}
```

```text
Ok({ port: 8080, name: "canoa", debug: false })
Err("\"80x\" is not a port")
```

`load` takes a function, so a test needs no real variables.

### JSON lines

One JSON value on each line is a good format for a log. A line that is broken must not stop the
rest:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Event = { at: int, kind: string, note?: string }

fn readEvents(text: string): [Event[], string[]] {
  let events: Event[] = []
  let problems: string[] = []
  for (const [i, line] of text.lines().entries()) {
    match (json.decode<Event>(line)) {
      .Ok(event) => events.push(event),
      .Err(error) => problems.push(`line ${i + 1}: ${error.message} at ${error.path}`),
    }
  }
  return [events, problems]
}

export fn main() {
  const [events, problems] = readEvents(
    `{"at": 1, "kind": "start"}\n{"at": "x"}\n{"at": 9, "kind": "stop"}`,
  )
  print(events.map((event) => json.encode(event)).join("\n"))
  print(problems)
}
```

```text
{"at":1,"kind":"start"}
{"at":9,"kind":"stop"}
["line 2: expected a number, found a string at $.at"]
```

### Files

`std:` has no files in 0.1. Declare the one function that you need, with a body for each
target. `Result<T, Error>` turns the exception of the target into an `.Err`:

<!-- test: run -->
```canoa
#if (ts) {
  import { readFileSync } from "ts:node:fs"
}

#if (swift) {
  import "swift:Foundation"
}

extern fn readText(path: string): Result<string, Error> {
  ts`readFileSync(path, "utf8")`
  rust`std::fs::read_to_string(path)`
  swift`try String(contentsOfFile: path, encoding: .utf8)`
  kotlin`java.io.File(path).readText()`
}

export fn main() {
  match (readText("/no/such/file.txt")) {
    .Ok(text) => print(text.lines().length),
    .Err(_) => print("cannot read it"),
  }
}
```

```text
cannot read it
```

[Chapter 24](24-calling-native-code.md) explains each part, and how to write a file.

## Async

### Retry with a limit

Wait longer after each failure, and stop after some tries:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn retry<T>(limit: int, action: async (attempt: int) => Result<T, string>): Result<
  T,
  string,
> {
  let pause = 2
  let attempt = 1
  while (true) {
    const result = await action(attempt)
    if (result is .Ok || attempt == limit) {
      return result
    }
    await time.sleep(pause)
    pause *= 2
    attempt += 1
  }
}

export async fn main() {
  const answer = await retry(4, async (attempt) => {
    print(`try ${attempt}`)
    const result: Result<string, string> = attempt < 3 ? .Err("busy") : .Ok("connected")
    return result
  })
  print(answer)
}
```

```text
try 1
try 2
try 3
Ok("connected")
```

### Load many and keep the names

Start all calls, then collect the results into a map. The total time is the time of the
slowest one:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn load(city: string): int {
  await time.sleep(city.count())
  return city.count() * 3
}

async fn loadAll(cities: string[]): Map<string, int> {
  const temperatures = await Task.all(cities.map((city) => spawn load(city)))
  return Map(cities.map((city, i) => [city, temperatures[i]]))
}

export async fn main() {
  print(await loadAll(["Recife", "Natal", "Rio"]))
}
```

```text
Map { "Recife": 18, "Natal": 15, "Rio": 9 }
```

With hundreds of calls, limit how many run at a time
([chapter 18](18-async.md#limit-the-work-in-progress)).

### Debounce

Debounce means: when a new event comes, cancel the timer of the last one. A task cannot be
cancelled in Canoa 0.1, so there is no function `debounce` as in TypeScript. What works is to
let each timer end and to ask then if it is still the newest:

<!-- test: run -->
```canoa
import * as time from "std:time"

let newest = 0

async fn search(text: string) {
  newest += 1
  const mine = newest
  await time.sleep(60)
  if (mine == newest) {
    print(`search for ${text}`)
  }
}

export async fn main() {
  spawn search("c")
  spawn search("ca")
  spawn search("canoa")
  await time.sleep(150)
  spawn search("river")
}
```

```text
search for canoa
search for river
```

The old tasks still sleep to their end, and the program does not stop before that. For a few
events per second this costs nothing that you can notice. In a browser, `setTimeout` and
`clearTimeout` of the page are the other way ([chapter 25](25-typescript-libraries.md)).

## Exercises

1. Write `fn duration(seconds: int): string` that gives `"1h 02m 05s"`, `"2m 05s"` or `"5s"`.
2. Write `fn merge<K extends Hashable>(a: Map<K, int>, b: Map<K, int>): Map<K, int>` that adds the
   counts of two maps.
3. Give the undo recipe a method `redo(&self): bool`.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn duration(seconds: int): string {
  const two = (n: int) => string(n).padStart(2, "0")
  const hours = seconds.div(3600)
  const minutes = seconds.div(60) % 60
  const rest = seconds % 60
  if (hours > 0) {
    return `${hours}h ${two(minutes)}m ${two(rest)}s`
  }
  return minutes > 0 ? `${minutes}m ${two(rest)}s` : `${rest}s`
}

fn merge<K extends Hashable>(a: Map<K, int>, b: Map<K, int>): Map<K, int> {
  let sum = a
  for (const [key, count] of b.entries()) {
    sum.set(key, (sum.get(key) ?? 0) + count)
  }
  return sum
}

type History<T> = { past: T[] = [], now: T, future: T[] = [] }

impl History<T> {
  fn redo(&self): bool {
    if (self.future.length == 0) {
      return false
    }
    self.past.push(self.now)
    self.now = self.future.splice(-1)[0]
    return true
  }
}

export fn main() {
  print([3725, 125, 5].map(duration))
  print(merge(Map([["a", 1], ["b", 2]]), Map([["b", 3], ["c", 4]])))
  let text: History<string> = { now: "a", future: ["abc", "ab"] }
  print(text.redo())
  print(text)
}
```

```text
["1h 02m 05s", "2m 05s", "5s"]
Map { "a": 1, "b": 5, "c": 4 }
true
{ past: ["a"], now: "ab", future: ["abc"] }
```

</details>

---

[Previous: The toolchain](28-toolchain.md) · [Contents](README.md) · [Next: Project: a calculator language](30-project-calculator.md)
