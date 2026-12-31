# The language server, the editor extensions and the grammars

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter says how Canoa works inside an editor. It gives the language server `canoa lsp`: its process, its loop, the sync of documents, the two tiers of diagnostics, positions, and an exact algorithm for each feature. It gives the TypeScript engine of step M7 and its fallback, the tests of the server, the VS Code extension, the Zed extension, the tree-sitter grammar, and the one source of the keyword and operator lists. It makes TOOL7 and TOOL8 exact, with the parts of FFI5a, FFI9, PRJ5, ID2, ID3, TEST2 and ROAD that touch the editor.

The decisions in `../decisions/` win, then the foundation chapters. A decision is cited by its id in parentheses, for example (TOOL7). A sentence marked "(CD-editors-n)" is a chapter decision: the decisions and the foundation chapters do not fix the point, and this chapter fixes it with the simplest rule that fits the goals and the rules around it. Section 12 lists all chapter decisions and the problems that this chapter found.

Each part has a stage mark. **[0.1]** is in the release 0.1. **[next]** comes in the first releases after 0.1. **[later]** comes after them (ROAD). A part with no mark is [0.1]. Inside [0.1], the step of ROAD that builds a part is named where it matters: the VS Code extension and the features at M4, the tree-sitter grammar and Zed at M6, the TypeScript engine at M7 (TOOL8).

Other chapters hold rules that this chapter uses and does not repeat:

- `architecture.md`: the crates `canoa_ide`, `canoa_lsp` and `canoa_host`, the workspace and snapshots (section 12), the loop of the language server (section 13.4), span maps (section 14), and the line index (section 5.7).
- `../language/grammar.md`: the tokens, the end of a statement, the syntax tree, the vocabulary of section 8.4 for the grammars, and the canonical format.
- `../language/types-and-checking.md`: scopes, the lookup of names and members, the leading dot and expected types, and foreign values.
- `../language/interop.md`: raw text, the TypeScript check (sections 6.7 and 12), the editor part of FFI5a (section 6.12), and the recorded API (section 10.2).
- `../language/diagnostics.md`: the diagnostic value, fixes and the code table.
- `../language/typescript-forms.md`: the rounds of `canoa fix` (section 2.7), which the source action "fix all" uses.
- `cli-and-projects.md`: the command line, `canoa.json` and its JSON Schema (section 5.5), and how an editor finds the executable (section 9).
- `npm-and-vite.md`: the npm scope and the launcher (sections 3.1 and 3.5), and the release (section 4.4).
- `testing.md`: the test suites and CI.

## Contents

1. [Terms](#1-terms)
2. [The language server: process and loop](#2-the-language-server-process-and-loop)
3. [The features](#3-the-features)
4. [The TypeScript engine [0.1, step M7]](#4-the-typescript-engine-01-step-m7)
5. [Tests of the server](#5-tests-of-the-server)
6. [The VS Code extension](#6-the-vs-code-extension)
7. [The Zed extension](#7-the-zed-extension)
8. [The tree-sitter grammar](#8-the-tree-sitter-grammar)
9. [One source for keywords and operators](#9-one-source-for-keywords-and-operators)
10. [Budgets](#10-budgets)
11. [Stage notes](#11-stage-notes)
12. [Chapter decisions and problems](#12-chapter-decisions-and-problems)

## 1. Terms

- **Editor.** A program in which a person edits Canoa files: VS Code or Zed in 0.1.
- **Client.** The part of the editor that speaks the Language Server Protocol (LSP) with the server. In VS Code it is the extension with the library `vscode-languageclient`; in Zed it is Zed itself.
- **Server.** The process `canoa lsp` (TOOL7).
- **Message.** One JSON-RPC message of LSP: a request (it has an id and needs an answer), a notification (no id, no answer), or a response.
- **Document.** A text that the client has opened with `textDocument/didOpen` and not yet closed. Its **version** is the integer that the client sends with each change.
- **Open file.** A source file whose text comes from a document, not from the disk.
- **Root package.** The package of a `canoa.json` that the server uses as the root of a build unit (PRJ4; `architecture.md`, section 1). Section 2.2 says which ones exist.
- **Owner of a file.** The root package whose folder holds the nearest `canoa.json` at or above the file (section 2.2).
- **Workspace.** The value `Workspace` of `architecture.md`, section 12.2: the slots of one build unit. **Snapshot.** An immutable view of a workspace (TOOL1).
- **Loose file.** A source file with no `canoa.json` at or above its folder, a source file outside the build unit of its owner, or a document whose URI does not have the scheme `file` (section 2.2).
- **Tier 1** and **tier 2.** The two sets of diagnostics of TOOL7 (`architecture.md`, section 1): tier 1 holds the diagnostics of the project model and of steps 1 to 3; tier 2 holds the warnings that read facts (after step 4), the diagnostics of step 5 and the diagnostics of stage B. The API comparison of stage A, `canoa check --compile` and the host checks never reach the editor (TOOL7).
- **Job.** Work that runs on a helper thread and ends with an event: a tier-2 job or a stage-B job (`architecture.md`, section 13.4).
- **Offset.** A UTF-8 byte offset in the text of one file (`architecture.md`, section 5.1). **LSP position.** A line and a character in the encoding of section 2.7.
- **Foreign place.** An offset where a request is about a TypeScript value or raw `ts` text, by the table of section 4.6. It does not depend on the engine. **Foreign position.** A foreign place whose engine is running: there the TypeScript engine answers (section 4.6).
- **Engine.** The child process `tsc --api` of the project's `typescript` package (TOOL7, FFI5a; section 4).
- **Check folder.** The folder `.canoa/check/ts/` of a root package (ID3; `../language/interop.md`, section 12.2).
- **Generated list.** A list of keywords or operators in an editor file that a test of `canoa_syntax` writes from the tables `KEYWORDS` and `OPERATORS` (TOOL8; section 9).
- **Canonical shape** of a raw text: its opening fence is the last thing on its line, and its closing fence is the first thing on its line after white space (TOOL8; `../language/grammar.md`, section 3.8).
- **Scene.** A test of the server: a list of messages sent to the server and the answers expected from it (TEST2; section 5).

## 2. The language server: process and loop

### 2.1 The command and the transport

1. `canoa lsp` starts the server (TOOL7). The function is `canoa_lsp::run_lsp` (`architecture.md`, section 4.4). The transport is JSON-RPC 2.0 with `Content-Length` frames on standard input and output, through the crate `lsp-server` 0.10.0. A frame of more than 16 MiB, or a header part of more than 8 KiB, is an error of the client, as in the service: the server writes a log line, gives no memory for the frame, and ends with 1 (rule 4). `Connection::stdio` of the crate has no such limit, so the server reads the frames with `canoa_host::read_frame`. The types of the messages come from `gen-lsp-types` 0.11.0 (`architecture.md`, section 4.3).
2. The command takes no argument. It accepts the argument `--stdio` and ignores it, because some clients add it. Any other argument, also `--message-format` and `--timings`, writes one line to standard error, "canoa lsp takes no argument except --stdio.", and ends the process with exit code 2, the code of a configuration error (TOOL5). (CD-editors-1) `--help` is the one exception: it prints the help of the command and exits with 0 (`cli-and-projects.md`, section 4.15).
3. Standard error is the log of the server. The server writes a log line for each `HostError` (`architecture.md`, section 13, CD-architecture-36), for each panic that the catch of `architecture.md`, section 16 stops, for each start and end of the engine, for each call that the engine answers with an error (section 4.7), and for each error response of the client (section 2.5, rule 7). It writes no other line. It sends no `window/logMessage`.
4. The exit codes are those of `architecture.md`, section 13.4, point 5: 0 when `exit` comes after `shutdown`, 1 when `exit` comes without `shutdown` or when the input ends or holds a wrong frame before `exit`. 3 when a panic outside the steps ends the loop (`architecture.md`, section 16, rule 4): at the start, while the server applies a text event or a new load of a build unit, or in a thread outside every request and every job.
5. The server writes no file, except the files of the check folder of each root package (TOOL7; section 2.6, rule 6, and section 4.4) and the file `.canoa/tsconfig.json` of that package. A stage-B job writes that file with its fixed bytes (`npm-and-vite.md`, section 8.4) when they differ, as stage B of `canoa check` does (FFI11; `cli-and-projects.md`, section 10.1, CD-cli-40; section 12.2, problem 21).

### 2.2 Root packages, workspaces and loose files

A project can hold several packages: the template `workspace` of PRJ3 puts several packages around one `shared/` folder, and an editor opens their common folder. Each package with its dependencies is one build unit (PRJ4), and a workspace holds one build unit (`architecture.md`, section 12.2). So the server holds one workspace for each root package that it uses. (CD-editors-2)

1. **The owner of a file.** For a path `p`, walk from the folder of `p` up to the root of the file system. The first folder that holds a file `canoa.json` is the folder of the owner of `p`. With no such folder, `p` has no owner.
2. **The workspace folders.** The client gives them in `initialize`: the list `workspaceFolders`, else the one folder `rootUri`, else none.
3. **Workspaces at the start.** For each workspace folder that holds a file `canoa.json` directly, in the order of the list, the server makes the workspace of that root package (rule 5). This is the start of `architecture.md`, section 13.4, point 1.
   **The packages inside a folder.** At the first `workspace/symbol`, `workspace/diagnostic` or `workspace/willRenameFiles`, the server also makes the workspace of each package inside a workspace folder: the nearest folders first, at most 32 root packages in all, without the folders `node_modules`, `target`, `dist`, `build` and those whose name starts with a dot, and after at most 10,000 folders. A `canoa.json` that the client reports as created is looked at in the same way at the next such request. A package whose `canoa.json` is gone takes no part in these answers. (CD-editors-66)
4. **Workspaces made later.** On `didOpen` of a source file whose owner has no workspace yet, the server makes the workspace of the owner (rule 5) before it handles the text. A workspace lives until the server ends.
5. **Making a workspace.** `Workspace::new(threads)` (`architecture.md`, section 12.2). Read the root `canoa.json` with `canoa_host` and call `set_text` with it. Take a snapshot; for each dependency package of the project model whose `canoa.json` has no slot, read it and call `set_text`; repeat until no new package appears. Then call `find_sources` on the source folder of each package (`architecture.md`, section 13.1, rule 3), call `set_missing_folders` with the `Package::source` of each folder of `Sources::missing`, and call `set_text` for each file that is not open, or `set_not_utf8` when the file is not UTF-8. For each open document whose path is in the build unit, call `set_text` with the text of the document. Workspace paths are relative to the folder of the root `canoa.json` (`architecture.md`, section 1).
   **Discovery again.** After a `canoa.json` of a workspace gets a new text (a sync event of section 2.4), the server does the discovery of this rule again for that workspace: it reads each package of the new project model that has no slot, then the sources of every source folder of the model, and it calls `set_missing_folders` again. It calls `set_text` for each file that the workspace does not hold yet, and `remove` for each `canoa.json` and source file that the model no longer reaches. So the workspace always holds exactly the files of this rule. (CD-editors-52)
6. **One text, several workspaces.** A source file can be in the build unit of several root packages: a file of `shared/` is in the build unit of each package that lists `shared` as a dependency, and in the build unit of `shared` itself when `shared` has a workspace. Each text event of section 2.4 goes to every workspace whose build unit holds the path, each with its own workspace path.
7. **The workspace of a request.** A request about a file is answered from the workspace of the owner of the file. So the diagnostics of `shared/todo.cn` are those of the package `shared`, which checks the targets that `shared` promises (PRJ4).
8. **Loose files.** A document with no owner, a source file that the build unit of its owner does not hold (a file outside the source folder of its package), or a document with a URI whose scheme is not `file`, is a loose file. For a loose file the server gives only the diagnostics of the lexer and the parser (`canoa_syntax::parse`) and formatting (section 3.8). Every other request about a loose file is answered with the empty result of its method (`null` or an empty list). The first time the server sees a loose file, it sends one `window/showMessage` of type Info: "This file is not inside a Canoa package: no `canoa.json` above it. Only syntax errors and formatting work." For a file outside the source folder the text is "This file is outside the source folder of its package `<path of canoa.json>`. Only syntax errors and formatting work." (CD-editors-3)
9. **A path from a URI.** A URI with the scheme `file` becomes an absolute path: decode each `%XX`, and on Windows drop the `/` before the drive letter and write the drive letter in upper case. A path becomes a URI by the reverse steps. The server compares paths as strings after this step; it does not follow symbolic links. (CD-editors-4)

### 2.3 The loop

The loop is the algorithm of `architecture.md`, section 13.4, with the workspaces of section 2.2. One thread, the loop thread, owns every workspace and answers every message. All events reach it through one channel (`architecture.md`, CD-architecture-41). The events are:

| Event | Comes from |
| --- | --- |
| a message of the client | the forward thread of `lsp-server` |
| the end of a tier-2 job: the root package, the texts it was made for, its diagnostics and copies | the tier-2 thread |
| the end of a stage-B job: the root package, the texts it was made for, its diagnostics, the output files it wrote to the check folder | the stage-B thread |
| a frame of the engine, or its end | the reader thread of `Child` (section 4) |

The algorithm:

1. **Start.** Do the initialize handshake: answer `initialize` with the capabilities of section 2.8, then wait for `initialized`. Make the workspaces of section 2.2, rule 3. Register the file watchers: send the request `client/registerCapability` for `workspace/didChangeWatchedFiles` with the glob patterns `**/*.cn`, `**/*.canoa` and `**/canoa.json`, when the client says in `workspace.didChangeWatchedFiles.dynamicRegistration` that it can take it.
2. **Wait** for the next event. When no event comes for 100 ms, and a workspace has an open file with no current tier-2 result (section 2.6, rule 5), and no tier-2 job runs, start a tier-2 job (section 2.6, rule 4). Then wait again.
3. **Take all.** Move every event that is already in the channel into a queue, without waiting.
4. **Handle each event of the queue, in order,** by sections 2.4 to 2.6 and 4. A request is answered by section 2.5.
5. **Go to point 2**, until the event `exit` ends the loop.

The loop thread never waits for a job or for the engine. It never runs a target tool (TOOL13; `architecture.md`, section 13.2, rule 4).

### 2.4 Document sync and snapshots

The sync is full text: each change sends the whole text of the document (`TextDocumentSyncKind.Full`; `architecture.md`, section 13.4, point 1). The server keeps, for each document, its path, its version and its text.

| Notification | What the server does |
| --- | --- |
| `textDocument/didOpen` | Keep the document. For a source file, make the workspace of its owner when it has none (section 2.2, rule 4). For each workspace whose build unit holds the path, call `set_text` with the text. A `canoa.json` is handled the same way, for the workspaces whose project model reads it. |
| `textDocument/didChange` | Replace the text and the version of the document. Call `set_text` as for `didOpen`. |
| `textDocument/didClose` | Forget the document. For each workspace whose build unit holds the path: read the file from the disk and call `set_text`, or call `remove` when the file does not exist. |
| `textDocument/didSave` | Put into the stage-B queue each root package whose build unit holds the file or whose project model reads it (section 2.6, rule 6). |
| `workspace/didChangeWatchedFiles` | For each path that is not an open document: when it is a `.cn` or `.canoa` file, read it and call `set_text`, or call `remove` when it does not exist, in each workspace whose build unit holds the path or whose source folders hold it; when it is a `canoa.json`, do the same in each workspace whose project model reads it. A new `canoa.json` with no workspace makes none. |

Rules:

1. `set_text` with a text equal to the text of the slot changes nothing (`architecture.md`, section 12.2). So an editor that sends a change with no new text costs nothing.
2. A request takes `Workspace::snapshot()` of the workspace of section 2.2, rule 7, right before its handler runs. All work of the request uses that one snapshot. The snapshot is immutable, so the answer is a pure function of it (TOOL7).
3. The language id that the client sends is not read. The extension of the path decides: `.cn` and `.canoa` are source files (ID2), and a path whose last part is `canoa.json` is a project file.
4. A text that is longer than `u32::MAX` bytes is not given to the workspace. The server logs the `HostError::TooLarge` of `architecture.md`, section 5.1, rule 3, and the file keeps its last text.
5. **The edit counter.** The server keeps one counter for each workspace. It grows by one at each call of `set_text`, `set_not_utf8` or `remove` on that workspace, except for a `didChange` whose text equals the text that the server keeps for the document. A job records the counter of its workspace when it takes its snapshot (section 2.6, rule 5). (CD-editors-51)

### 2.5 Cancelled requests and later changes

A request in the queue of section 2.3 is handled by these rules, in this order (TOOL7; `architecture.md`, section 13.4, point 4):

1. **Cancelled.** When a `$/cancelRequest` for its id stands later in the queue, answer the error `RequestCancelled` (-32800). A cancel for a request that was already answered is ignored.
2. **A later change.** An event later in the queue that changes a text, such as a `didChange` or `didClose` of the document of the request, has no effect on the request: rules 3 to 6 apply to it, and it is answered on the snapshot of the state before that event (section 2.4, rule 2). The server never answers `ContentModified` (-32801) because of a change in its queue (TOOL7; LSP 3.17). An answer with edits (formatting, code actions) holds edits of the text before that change; a client that can no longer use an answer cancels its request (LSP 3.17).
3. **Shutdown.** After `shutdown`, every request is answered with the error `InvalidRequest` (-32600), as LSP requires.
4. **Unknown method.** A request of a method that the server does not announce in section 2.8 is answered with the error `MethodNotFound` (-32601). An unknown notification is ignored.
5. **Answer.** Otherwise take the snapshot and call the handler of the method (section 3) inside the catch of `architecture.md`, section 16. A panic outside the steps gives the error `InternalError` (-32603) with the message of `architecture.md`, section 16, rule 4, and the server goes on. A panic inside a step is the diagnostic CN0001 (TOOL12).
6. **Engine requests.** A request that goes to the engine (section 4.6) is not answered at once. The server keeps it with its id and answers when the engine answers (section 4.7). A cancel that comes while it waits answers -32800 at once, and the late answer of the engine is dropped. The request keeps its snapshot, the line index of its text and the `OutputFile` `G` that its question used (section 4.5). Its answer, from the engine or from Canoa after an error, the time limit or the end of the engine (sections 4.3, 4.7 and 4.8), is made and converted with them, also when a change of the document came while it waited.
7. **Responses of the client.** The client answers the requests of the server (`client/registerCapability` and the refresh requests of section 2.6, rule 7). The server reads each such response and drops it; an error response gives one log line (section 2.1, rule 3).

So every request is answered on the state that the events before it made, and a request whose `$/cancelRequest` stands later in the same queue costs no work.

### 2.6 The two tiers of diagnostics

Diagnostics are pulled (TOOL7). The client asks with `textDocument/diagnostic`; the server never sends `textDocument/publishDiagnostics` in 0.1. A client that does not announce `textDocument.diagnostic` in its capabilities gets no diagnostics, and the server sends one `window/showMessage` of type Warning: "This editor does not pull diagnostics (LSP 3.17), so Canoa shows none." Pushed diagnostics for such clients are [next]. (CD-editors-5)

1. **Tier 1** is computed for every pull, on the snapshot of the pull: `canoa_ide::diagnostics(s, file, Tier::One)`, the diagnostics of steps 1 to 3 of the file (`architecture.md`, section 3.4). For a `canoa.json`, tier 1 is the diagnostics of the project model on that file (`../language/diagnostics.md`, section 8.1: CD-diagnostics-32 gives the tier, CD-diagnostics-35 says what the project model checks). Tier 1 of the root `canoa.json` also holds the CN0001 of step 2 of the snapshot (TOOL12; `architecture.md`, section 16, rule 2).
2. **Tier 2** is the diagnostics of the step `4+` (the warnings that read facts, among them the initializer warning of VAL8; `../language/diagnostics.md`, section 8.1) and of step 5 (the copy warnings, hints and lints), and the diagnostics of stage B (TOOL7). The server never computes them for a pull. A pull returns a tier-2 result or a stage-B result only when it is current (rule 5). The warnings that read facts follow MOD7: none is given in a body that reaches an error, and none reads the facts of a function whose body reaches an error. So an error in one file removes no tier-2 warning of a body that does not reach it. The CN0001 of step 4 is a tier-2 diagnostic of the root `canoa.json`, and the CN0001 of step 7 is a stage-B diagnostic of it.
3. **The answer of a pull** is the full report: the diagnostics of tier 1, of the current tier-2 result and of the current stage-B result of the file, with equal values given once, sorted by the total order of `architecture.md`, section 5.5. Its `resultId` is the decimal text of a counter of the file that grows by one each time the list differs from the list of the last answer. When the client sends `previousResultId` equal to the current id and the list is equal, the answer is the report of kind `unchanged`. (CD-editors-6)
4. **A tier-2 job** starts at point 2 of section 2.3. It takes the snapshot of one workspace and calls `canoa_ide::diagnostics(s, file, Tier::Two)` for each open file of that workspace whose owner is that root package; that function calls `build` with `Goal::Copies` (`architecture.md`, section 4.4). The job also keeps the copies of that build, which the inlay hints show (section 3.12). One tier-2 job runs at a time for all workspaces; when several workspaces wait, the first in the order in which they were made goes first. (CD-editors-7)
5. **A current result.** A job records the edit counter of its workspace (section 2.4, rule 5) when it takes its snapshot. Its result is current while the counter keeps that value, so any change of a text of the build unit makes every result of the workspace old. An old result is kept until the next job of the same kind for that workspace ends, but it is never returned. (CD-editors-51) A job that panics outside the steps ends with no diagnostics; that empty result is current for the texts of its snapshot like any result (`architecture.md`, section 16, rule 4).
6. **Stage B.** The server keeps one stage-B queue for all workspaces: a list of root packages, each at most once, in the order in which a save put them there (section 2.4). A `didOpen` puts `R` there too while its engine has not started and the project has a `typescript` package with one, so that the engine answers with no save (CD-editors-78). When no stage-B job runs, the first root package `R` of the queue leaves it, and a job starts for `R` when `R` has the target `ts` and tier 1 of its build unit has no error (`architecture.md`, sections 3.2 and 12.4, CD-architecture-32); otherwise nothing starts for `R`. One stage-B job runs at a time, as `architecture.md`, section 13.4 says; a save during the job of `R` puts `R` into the queue again, so the job runs again after it. The job runs stage B of `architecture.md`, section 3.2 on its own thread: it finds the project's `tsc` (`../language/interop.md`, section 12.1, rule 1); it runs steps 5 and 6 for the `ts` target with `--debug`, the `platform` of `canoa.json` and `EmitOptions::check_layout`, takes the runtime file of step 7, writes the folder of `../language/interop.md`, section 12.2, and writes `.canoa/tsconfig.json` of `R` when its bytes differ (`cli-and-projects.md`, section 10.1, CD-cli-40); it runs `tsc` and maps its errors with `map_tool_errors` (`architecture.md`, sections 12.7 and 14.3); it keeps the diagnostics of `ToolPlace::File` and drops those of `ToolPlace::Native`, because the client pulls diagnostics only for Canoa documents and the editor's own TypeScript tools show the errors of other files (FFI11). When the `tsc` cannot run (no `typescript` package, no platform package, no runtime), the result of the job is the one warning `typescript-not-checked` on the key `ts` of `"targets"` in the root `canoa.json` (`../language/diagnostics.md`, section 7.12), with the reason of `../language/interop.md`, section 12.2, rule 3, as in `canoa check`. An error of `tsc` that names no file, and a run of `tsc` that ends with a status other than 0 and prints no error line, give the same warning with the reasons of that rule. With the first, the job keeps the mapped errors too. (CD-editors-50)
7. **Refresh.** When a job ends and its result changed the list of a file, the server sends `workspace/diagnostic/refresh` when the client announces `workspace.diagnostics.refreshSupport`. The client then pulls again. When a tier-2 job ends, the server also sends `workspace/inlayHint/refresh` and `workspace/semanticTokens/refresh`, each when the client announces its `refreshSupport`: the hints of copies come from the job, and the types and the kinds of names of an open file can follow a change of another file. (CD-editors-61)
8. **Project diagnostics.** The client pulls the diagnostics of a `canoa.json` only when it has opened it. When the project model of a workspace has an error, or a build of the workspace gave a CN0001 of a project step, and no `canoa.json` of that workspace is open, the server sends one `window/showMessage` of type Error with the text "`<path>`: `<message>`" of the first such error in the order of `architecture.md`, section 5.5, where `<path>` is the workspace path of the file, and sends it again only when that first error changes. A warning of a `canoa.json` (`typescript-not-checked`) gives no message. (CD-editors-8)

**The fields.** A `Diagnostic` of `canoa_base` becomes an LSP diagnostic by this table:

| LSP field | Value |
| --- | --- |
| `range` | the primary span, converted by section 2.7 |
| `severity` | `error` is 1, `warning` is 2, `hint` is 4 |
| `code` | the code as a string, `"CN2003"` |
| `codeDescription.href` | `https://canoalang.org/errors/CN2003`, the address of the page of the code (TOOL5; `../language/diagnostics.md`, section 6.4); absent for a code CN0xxx, which has no page (CD-editors-49) |
| `source` | `Diagnostic::source` (`architecture.md`, section 5.5): `"canoa"`, or for `target-text-error`, `target-text-warning` and `internal-target-error` the tool that their first note names, such as `"tsc"` |
| `message` | the message; when the diagnostic has notes, one empty line and then the notes, one on each line |
| `relatedInformation` | one entry for each label: its file, its span and its text, in the order of the labels |
| `tags` | `[1]` (Unnecessary) when the mark "unnecessary" is set (`../language/diagnostics.md`, section 2.5) |

A label in a file that the client cannot open (a declaration file `canoa:prelude/core.canoa`) is dropped from `relatedInformation`. (CD-editors-9)

### 2.7 Positions

1. **The encoding.** In `initialize` the client lists the encodings it accepts in `general.positionEncodings`. The server takes `utf-8` when the list holds it, and `utf-16` in every other case, also when the list is absent. It names its choice in `positionEncoding` of its capabilities (TOOL7; `architecture.md`, section 13.4, point 1). VS Code offers only UTF-16 (evidence `canoa-specs/survey/research-editors.md`, section 3.3). (CD-editors-10)
2. **From an offset to a position.** `LineIndex::line_col(text, offset, encoding)` of `architecture.md`, section 5.7, with the text of the snapshot. A span becomes a range of two positions.
3. **From a position to an offset.** `LineIndex::offset(text, position, encoding)`. A character past the end of its line gives the end of the line; a line past the end gives the end of the text. A character that falls inside a scalar (inside a surrogate pair in UTF-16, inside a multi-byte scalar in UTF-8) gives the offset after the scalar.
4. **The line index** of a text is made with `LineIndex::new` from the text of the slot in the snapshot, for a source file and a `canoa.json` alike (`architecture.md`, section 5.7). The server keeps one line index for each text and makes it again when the text changes.
5. **The engine** uses UTF-16 offsets from the start of a file (`../language/interop.md`, section 6.12, rule 2). Section 4.5 gives that conversion.

### 2.8 The capabilities

The server answers `initialize` with these capabilities and no others (CD-editors-11):

| Capability | Value | Feature |
| --- | --- | --- |
| `positionEncoding` | `"utf-8"` or `"utf-16"` | section 2.7 |
| `textDocumentSync` | `{ openClose: true, change: 1, save: { includeText: false } }` (1 is Full) | section 2.4 |
| `diagnosticProvider` | `{ identifier: "canoa", interFileDependencies: true, workspaceDiagnostics: true }` | sections 2.6 and 3.2 |
| `completionProvider` | `{ triggerCharacters: [".", "\"", ":", "/"], resolveProvider: true }` | section 3.3 |
| `hoverProvider` | `true` | section 3.4 |
| `definitionProvider` | `true` | section 3.5 |
| `typeDefinitionProvider` | `true` | section 3.14 |
| `signatureHelpProvider` | `{ triggerCharacters: ["(", ","], retriggerCharacters: [")"] }` | section 3.6 |
| `referencesProvider` | `true` | section 3.10 |
| `documentHighlightProvider` | `true` | section 3.10 |
| `renameProvider` | `{ prepareProvider: true }`; `true` when the client does not announce `textDocument.rename.prepareSupport` | section 3.10 |
| `semanticTokensProvider` | `{ legend, full: true }` | section 3.11 |
| `inlayHintProvider` | `true` | section 3.12 |
| `documentSymbolProvider` | `true` | section 3.7 |
| `workspaceSymbolProvider` | `true` | section 3.16 |
| `foldingRangeProvider` | `true` | section 3.15 |
| `selectionRangeProvider` | `true` | section 3.15 |
| `workspace.fileOperations.willRename` | the files `**/*.{cn,canoa}` and those of TypeScript and JavaScript, and every folder | section 3.17 |
| `documentFormattingProvider` | `true` | section 3.8 |
| `codeActionProvider` | `{ codeActionKinds: ["quickfix", "source.fixAll.canoa"] }` | section 3.9 |

`serverInfo` is `{ name: "canoa", version: <the version of the binary> }`. The server reads from the capabilities of the client only `general.positionEncodings`, `textDocument.diagnostic`, `workspace.diagnostics.refreshSupport`, `workspace.didChangeWatchedFiles.dynamicRegistration`, `textDocument.rename.prepareSupport`, `workspace.workspaceEdit.documentChanges`, `workspace.inlayHint.refreshSupport` and `workspace.semanticTokens.refreshSupport`. It sends no snippet, so it does not read `snippetSupport`.

The requests that the server serves in 0.1 are therefore: `initialize`, `shutdown`, `textDocument/diagnostic`, `textDocument/completion`, `completionItem/resolve`, `textDocument/hover`, `textDocument/definition`, `textDocument/typeDefinition`, `textDocument/signatureHelp`, `textDocument/references`, `textDocument/documentHighlight`, `textDocument/prepareRename`, `textDocument/rename`, `textDocument/semanticTokens/full`, `textDocument/inlayHint`, `textDocument/documentSymbol`, `textDocument/foldingRange`, `textDocument/selectionRange`, `textDocument/formatting`, `textDocument/codeAction`, `workspace/symbol`, `workspace/diagnostic` and `workspace/willRenameFiles`. The notifications it reads are `initialized`, `exit`, `$/cancelRequest`, the four of `textDocument` sync and `workspace/didChangeWatchedFiles`. It sends the requests `client/registerCapability`, `workspace/diagnostic/refresh`, `workspace/inlayHint/refresh` and `workspace/semanticTokens/refresh`, and the notification `window/showMessage`.

`architecture.md` assumes two tiers and these requests; it assumes no other request.

## 3. The features

Each feature is a function of `canoa_ide` on one snapshot (`architecture.md`, section 4.4). `canoa_lsp` converts the positions at the border (section 2.7) and builds the LSP value. The functions read the outputs of steps 1 and 3 (`Built::files`) and the signatures; none of them reads the text with a regular expression (evidence `canoa-specs/survey/poc-impl-editors.md`, the defects of the POC).

### 3.1 Shared steps

**The token at an offset.** For an offset `o` in a file, the **left token** is the last significant token (not trivia) of the tree whose start is before `o`. The **word at `o`** is the token of kind `IDENT` or of a keyword kind whose range holds `o` or ends at `o` (two such tokens never touch, so at most one qualifies). In the content of a raw text, which is one token, the word at `o` is the longest run of ASCII letters, digits, `_`, `$` and scalars outside ASCII that holds `o` or ends at `o`, because the engine answers there in TypeScript (CD-editors-54). The **word range** is the range of the word, or the empty range at `o` when there is no word.

**The target of a name.** The algorithm `resolve(file, o)` finds what the name at `o` names. Its result is a **target**: a local of a body, a declaration (`DefId`), a field or a variant of a declaration, a module, a type parameter, a primitive type, or a foreign value (a name of a `ts:` import, or a member of a foreign value).

1. Search `FileHir::index.occurrences` (sorted by span; `architecture.md`, section 7.2) for the occurrence `O` whose span holds `o`; when none holds it, the occurrence whose span ends at `o`. With none, the result is none.
2. By the role of `O`:
   - `Decl`: the thing that `O` declares: the item whose name has the span of `O`, else the local whose span in `BodySpans::locals` is the span of `O`, else the field, the variant or the payload field whose name has that span.
   - `Ref`, `Member`, `ShorthandField`: in the body whose span holds `O`, the expression with the smallest span that holds the span of `O` and has a `res` (`BodyTypes::res`). `Res::Local` gives the local, `Res::Def` the declaration, `Res::Field` and `Res::Variant` the field and the variant, `Res::Module` the module, `Res::Foreign` a foreign value. A shorthand field `{ title }` gives the local `title`. In a record literal that lists variants, the name of an entry gives its variant.
   - `ImportName`, `ImportAlias`: the declaration that the import target of the import exports under the imported name; for a module alias, the module; for a foreign module (FFI4), a foreign value.
   - an occurrence in a type: the lookup of the name in the type space (`../language/types-and-checking.md`, sections 3.1 and 3.2), from the item that holds it: its type parameters, the module scope, the prelude scope. A primitive type name gives the primitive type.
3. When step 2 finds nothing, the result is none.

**The text of a type.** A type is written in hover and in the detail of completion items as the messages write it (`../language/diagnostics.md`, section 5): Canoa syntax, `{foreign}` for a foreign value, `{error}` for the error type. One function writes it for both. (CD-editors-12)

**The head of a declaration.** The source text of a declaration from its first token after its doc comment, attributes and marks, to the end of its signature: for a `fn`, up to its result type, or up to its parameters when it has none; for a `type`, an `enum` or an `extern type`, the whole declaration without a raw body; for a `const` or a `let`, up to its written type, or up to its pattern when it has none, followed by `: ` and the text of its type when the type is not written. Each run of white space, line ends included, becomes one space, and a comment inside it is removed. (CD-editors-13)

### 3.2 Diagnostics

`textDocument/diagnostic` returns the report of section 2.6, rule 3. The work is `canoa_ide::diagnostics(s, file, Tier::One)` on the snapshot of the pull, plus the kept results of tier 2 and stage B. A pull for a loose file returns the errors of `canoa_syntax::parse` of its text. A pull for a document that is not open returns the empty report.

`workspace/diagnostic` returns the same report for each file of each root package (section 2.2) that has a diagnostic, open or not, and for each file that `previousResultIds` names. A file with the result id that the client has is `unchanged`, and a file that is gone gets an empty full report. A file in the build unit of several root packages has the diagnostics of its owner. Tier 2 and stage B run as in section 2.6, so a file that is not open can have them only from stage B. The result ids of two root packages are never equal. VS Code sends this request again and again, so an answer with no change reads only what the last build kept. (CD-editors-67)

### 3.3 Completion

`textDocument/completion` calls `canoa_ide::completions(s, file, o)`. `isIncomplete` is true when names that need an import are left out (below), and false otherwise. When `o` is a foreign position, the request goes to the engine (section 4.6). The names of the packages of the targets are in section 3.18.

**The context.** The function finds the context of `o` from the tree, with the first row of this table that applies, where rows 10 and 11 come before rows 7 to 9 (CD-editors-14):

| # | Where `o` stands | Context | What it offers |
| --- | --- | --- | --- |
| 1 | inside a comment, a number, a `char` literal, the text of a template, the content of a raw text or of an attribute text; inside a string literal that rows 2 and 6 do not take | none | nothing; the content of a raw text has the names of section 3.18 |
| 2 | inside the `STRING_LIT` of an `ImportDecl` or an `ExportFromDecl` | module path | every module of the build unit, except the file itself, as the specifier that MOD1 writes from this file: `./days` for a module of the same package (relative to the folder of the file, with `../` where needed), `shared/todo` for a module of a dependency; then the `std` modules (`std:json`, ...), and the prefix of each target of the project (`ts:`). After a prefix, the modules of that target alone (section 3.18). The item replaces the text between the quotes. |
| 3 | inside the braces of an import clause | import names | the exported names of the import target that the braces do not list yet. For a foreign module, its names (section 3.18). |
| 4 | the left token is `.` or `?.`, and its parent is a `MemberExpr` | member | the members of the receiver (below) |
| 5 | the left token is `.`, and its parent is a `VariantExpr` or a `VariantPattern` (the leading dot) | variant | the variants of the expected enum (below) |
| 6 | inside a `STRING_LIT` whose expected type is a raw-value enum | raw value | each variant of that enum that has a raw value (below) |
| 7 | at a place where the grammar reads a `Type`: after the `:` of a parameter, a field, a binding or a result type; after `extends`; after `as`; inside type arguments; after the `=` of a `type` declaration; inside a `PathType` | type | the names of the type space at the place (`../language/types-and-checking.md`, section 3.2): type parameters, the types of the module and the imported types, the prelude types, the primitive types; then the module aliases, for `m.Type`; after `m.`, the types that the module `m` exports |
| 8 | at the start of an item: the top level of a module, the body of an `impl`, the body of a top-level `#if` branch, at a token with `nl` or after `;` | item | the words that start an item: at the top level `import`, `export`, `public`, `extern`, `async`, `fn`, `type`, `enum`, `impl`, `const`, `let`, `test`, `#if`; in an `impl` `fn`, `async`, `#if` |
| 9 | anywhere else in a body | expression | the names of the value space at `o`, with the variants of an expected enum after the locals and the parameters, each with its leading dot; then the names of the type space, then the keywords of the place (below) |
| 10 | at the name of a field in the braces of a record literal or a record pattern | field | the fields that are not there yet (below) |
| 11 | at a pattern with no dot, in an arm of a `match` or after `is`, at any depth, when the value that it tests is an enum | pattern | each variant with its leading dot, as `.Circle`: for a whole pattern of an arm, first those that no other arm of the `match` names |

**The members of a receiver** (row 4; a receiver in parentheses is the expression inside them), by the lookup of `q.name` of `../language/types-and-checking.md`, section 3.7, with `q` the expression before the `.`:

1. `q` is a module alias: the exported declarations of the module.
2. `q` names a type `T` or a prelude name space: the variants of the enum `T`; `from` and `all` of a raw-value enum; the static functions of the `impl` blocks of `T`; the static constants of the prelude.
3. `q` is a value of type `A`, from `BodyTypes::exprs`:
   - `{error}`: nothing;
   - `{foreign}`: the engine at M7 (section 4.6); nothing without it;
   - `T?`: the members of `T` by the next points; the checker then reports `optional-member` until the user writes `?.`;
   - a record: its fields; an enum narrowed to one variant: the payload fields of that variant; a raw-value enum: `raw`;
   - every type: the methods of the `impl` blocks of its declaration, and the methods of the prelude `impl` of a built-in type. A method marked `@property` is offered as a field.

**A name that needs an import** (rows 7 and 9). After the names that the file has, the row offers the names that the other modules of the build unit export and that the file does not import, and the `std` name spaces that it does not import. Row 7 offers the types and the name spaces, and row 9 also the values. A name that the list already has, or that the scope of the module has, is not offered again, and a re-exported name comes from the module that declares it. The item adds the import: the name goes at the end of the braces of a top-level import of that module, else a new line goes after the last top-level import, else at the start of the file. A `std` module gives `import * as json from "std:json"` (MOD1). Two modules that export one name give two items.

A large project exports thousands of names, so the row leaves some out: with a word at `o`, a name that does not have the letters of the word in their order, without regard to case; in row 9 with no word, a name whose value does not fit the expected type; and all after the first 100, in the order of the name that is the word, then the names that start with the word without regard to case, then those that fit, then those that start with the word in the same case, then the byte order of the label. Then `isIncomplete` is true, and the client asks again as the user types. (CD-editors-65)

**The expected type** (rows 5, 6, 9 and 10, and the order). It is the type that the checker itself gives to the place of the expression at `o`, after the inference of the body has settled: `canoa_check::expected_types` types the file again and returns the expected type of each expression, with the type arguments that the inference found. So every context of `../language/types-and-checking.md`, section 6.2 counts, also inside `? :`, `??`, an arm, a lambda and a generic call. `check` does not return these types, because they name types that no node has, and the later steps must not see them. Where the checker gives an expression no expected type, these places have one: an operand of `==`, `!=`, `<`, `<=`, `>` and `>=` has the type of the other operand, and the condition of an `if`, a `while` or a `? :` and an operand of `!`, `&&` and `||` is a `bool`. The error type, `void` and `{foreign}` count as no type. (CD-editors-15)

Let `D` be the expected type without its outer `?`. When `D` is an enum, row 5 offers its variants, and row 6 offers its variants that have a raw value when `D` is a raw-value enum. Otherwise the row offers nothing. In a pattern of an arm or after `is`, `D` is the type of the part of the value that the pattern tests: of the payload field in `.Ok(.Admin)`, of the element in `[.Admin, _]`, of the field in `{ role: .Admin }`, and of the whole value for the whole pattern.

**The fields of a record** (row 10). In a record literal, `D` is the expected type of the literal. For a record type, declared or inline, the row offers the fields that the literal does not write yet: first those that it must write, then those with a default value or an optional type, and after a spread all fields together. For an array of an enum, the row offers the variants with one payload field (`../language/types-and-checking.md`, section 5.5). In a record pattern, `D` is the type of the value that the pattern takes apart, and the row offers the fields that the pattern does not name yet. With another type, or when the literal alone gives the type, as in `print({ a: 1 })`, the place has the context of row 9. (CD-editors-62)

**A place with no name yet.** Such a place has no expression, so it has no type. When the word at `o` is empty and rows 1, 2 and 6 do not apply, the server makes a copy of the workspace with a temporary name at `o`, and reads the tree and the types of that copy. After `is` it also writes the missing dot. Two places with a name need a change too: a pattern on the line above an arm that starts with `.` gets a `,` after it, because `Ci` and `.Empty` on two lines are one path, and the name of a field in a record literal gets the temporary name as its end, so that a type that only the literal gives is not taken for a type that has the field. No label, detail or type of an item shows the temporary name. The document, its diagnostics and the edits keep the text of the user. (CD-editors-63)

**The names of the value space** (row 9), from the innermost scope out (`../language/types-and-checking.md`, section 3.2): the locals of the enclosing blocks whose declaration ends before `o` (from `BodyTypes::locals` and `BodySpans::locals`), the parameters of the enclosing functions and lambdas, the declarations of the module, the imported names and the module aliases, the prelude names. A name that an inner scope hides is not offered again.

**The keywords of the place** (row 9), by `../language/grammar.md`, sections 8.3 (the node kinds) and 3.4. The **expression words** are `match`, `try`, `await`, `spawn`, `new`, `async` (a lambda), `true`, `false` and `null`. In statement position (after a token with `nl`, after `;` or `{` in a block) the server offers `const`, `let`, `if`, `for`, `while`, `return`, `break`, `continue`, `#if` and the expression words. In an expression that is not at the start of a statement it offers the expression words, and right after `??` also `return`, `break` and `continue` (ERR1). `if` is a statement, never an expression: the conditional is `? :`. Inside a function of an `impl` that has a `self` parameter it also offers `self`. The words for later and the TypeScript words are never offered.

**The items.** Each `Completion` of `canoa_ide` becomes one LSP completion item:

| LSP field | Value |
| --- | --- |
| `label` | the name; a variant that the row offers with its leading dot is `.Left` |
| `kind` | `Local` is 6 (Variable), `Function` is 3, `Type` is 22 (Struct), `Field` is 5, `Variant` is 20 (EnumMember), `Module` is 9, `Keyword` is 14 |
| `detail` | the head line of the target of the item (section 3.4, part 1); for a field, with the type arguments of the receiver written in: `Box.value: User`, and `name: string` for a field of an inline record type; absent for a keyword. For an item with an import, `from "./todo"` alone; `completionItem/resolve` adds the head line on the next line |
| `additionalTextEdits` | the edit that adds the import, for a name that needs one; absent otherwise |
| `labelDetails` | `{ "description": <type> }`, when the client has `labelDetailsSupport` and the item has a value: the type of a local, a constant or a field, and the result type of a function that is not `async`, with the type arguments of the receiver written in. Absent when the type is `void`, or when a type parameter of the function leaves it open. For an item with an import, the description is the module as the import names it: `./todo`. |
| `sortText` | the index of the item in the list, in decimal, with zeros in front to the width of the largest index and at least four digits: `0000`, `0001`, ... |
| `filterText` | for row 6, the raw value of the variant as a string literal with its quotes, `"right"`; for another variant with its leading dot, the name without the dot; absent otherwise |
| `textEdit` | the `edit` of the `Completion`: it replaces the word range with the label (row 2: the text between the quotes; row 6: the whole literal, quotes included) |
| `insertTextFormat` | 1 (plain text); the server sends no snippet |
| `data` | `{ "uri", "version", "offset", "index" }`: the document, its version, `o` and the index of the item; absent on an item of the engine (section 4.7) |

The order of the list is the order of the groups of the context (for row 9: locals from the innermost scope out, parameters, module declarations, imported names, prelude names, types, keywords), and inside each group the byte order of the label. An item whose label and kind equal those of an item before it in the list is left out. (CD-editors-14)

In rows 4 and 9, when the place has an expected type, the items whose value fits it come first, and the order inside both parts stays. The value of a function is its result, and also the function itself where a function type is expected. A value fits its own type and the optional of it, an `int` fits `float`, `true` and `false` fit `bool`, `null` fits an optional type, `self` has the type of its `impl`, a type argument that the place leaves open takes every type, and a function fits a function type that passes more arguments. The items with an import come after all others. No name that the file has is left out for its type: `user` stays in the list where an `int` is expected, because `user.age` starts with it. An optional local that the flow facts show not to be `null` at `o` has its type without the `?`, here and in `labelDetails`. (CD-editors-64)

**Resolve.** `completionItem/resolve` fills `documentation`. When the document has the version of `data`, the server takes a snapshot, calls `completions` again at `data.offset`, takes the item at `data.index`, and when its label equals the label of the item, sets `documentation` to the Markdown of `resolve_completion`: the doc comment of the declaration (`../language/grammar.md`, section 2.4, rule 5). For an item with an import it also writes the head line into `detail`. In every other case it returns the item unchanged. (CD-editors-16)

```canoa
export enum Align: string { Left = "left", Right = "right" }

export enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

export fn pad(text: string, align: Align): string {
  return align == .Left ? `${text} ` : ` ${text}`
}

export fn area(shape: Shape): float {
  return match (shape) {
    .Circle(r) => Math.PI * r * r,
    .Rect(w, h) => w * h,
    .Empty => 0.0,
  }
}
```

In the file `layout.cn` above, completion after the `.` of `align == .` offers `Left` and `Right` (row 5: the type of the other operand); after the `.` at the start of an arm it offers `Circle`, `Rect` and `Empty` (row 5: the matched value). In a call `pad("x", "r")` with the cursor after `r`, it offers `.Right` with the filter text `"right"`, which the client matches against the `"r` typed so far, and the edit replaces `"r"` with `.Right` (row 6: the type of the parameter).

### 3.4 Hover

`textDocument/hover` calls `canoa_ide::hover(s, file, o)`. When `o` is a foreign position, the request goes to the engine (section 4.6).

1. `resolve(file, o)` (section 3.1). With no target, the answer is `null`.
2. The `range` of the answer is the span of the occurrence of step 1 of `resolve`.
3. The `contents` are Markdown (`MarkupKind.Markdown`), made of these parts, in this order, separated by one empty line (CD-editors-17):
   1. A fence tagged `canoa` that holds the **head line** of the target:
      - a local: `const name: T` or `let name: T` for a binding of a `const` or `let` statement, and `name: T` for a parameter, a lambda parameter, a loop binding and a pattern binding, with `T` the text of the type of the local;
      - a declaration: its head (section 3.1); for a function of an `impl`, the line `impl Name` before it;
      - a field: `Name.field: T`; a variant: `Name.Variant` followed by its payload fields in parentheses, and ` = <raw value>` for a raw-value enum;
      - a module: `module <path>`, with the module path of `../language/interop.md`, section 10.2, rule 3;
      - a type parameter: `<name> extends <constraint>`, or the name alone;
      - a primitive type: its name;
      - a foreign value: `<name>: {foreign}`, with the name of the occurrence (`textContent: {foreign}`).
   2. The text of the doc comment of the declaration, when it has one (`../language/grammar.md`, section 2.4).
   3. **The native signatures** (FFI9, rule 7; `../language/interop.md`, section 9.3, rule 7), for a declaration that is `public` or `extern`: for each target of the `targets` of the root `canoa.json`, in the order `ts`, `rust`, `swift`, `kotlin`, one line `**<target>**` and a fence tagged with the target name that holds the text of `Snapshot::native_head(def, target)` (`architecture.md`, section 11.5). That text is the entry of the declaration without `<kind> <name>: `: the native text and then its marks (`[free]`, `[if ios && !debug]`), as `../language/interop.md`, section 10.2 writes them. For a `public` declaration it is the line that `canoa sync` writes for it. A declaration that is `extern` and not `public` gets its entry from the same path (`../language/interop.md`, section 10.2, rule 6). A target for which `native_head` gives `None` has no line and no fence. `canoa_ide::hover` checks point 4 first, and it calls `native_head` only when the build unit has no error of steps 1 to 3. (CD-editors-18)
4. The native signatures need the facts of step 4 (`architecture.md`, section 11.5). When the build unit has an error of steps 1 to 3, part 3 is the one line "Native signatures appear when the package has no errors." (CD-editors-19)

```canoa
/** The text with one space on the side of the alignment. */
public fn pad(text: string, align: Align): string {
  return align == .Left ? `${text} ` : ` ${text}`
}

public enum Align: string { Left = "left", Right = "right" }
```

A hover on `pad` in this file `pad.cn`, in a package with the targets `ts` and `swift`, shows the fence `public fn pad(text: string, align: Align): string`, the doc text, then `**ts**` with the TypeScript head of `pad` and `**swift**` with its Swift head, each as the recorded API writes it.

### 3.5 Go to definition

`textDocument/definition` calls `canoa_ide::definition(s, file, o)`.

1. `resolve(file, o)`. With no target, the answer is `null`.
2. The location of the target:
   - a local: the span of its binding in `BodySpans::locals`;
   - a declaration, a field, a variant: the span of its name in its file (the `Decl` occurrence);
   - a module: the empty span at offset 0 of the module file;
   - a type parameter: the span of its name;
   - a primitive type, a prelude declaration or a `std` declaration: the span of its name in its declaration file. The client cannot open a path `canoa:...`, so the answer is `null` for a target in a declaration file (ids 0 to 9). (CD-editors-20)
   - a name of another language: the place of section 3.18, or that of the engine at a foreign position (section 4.7, point 4); else `null`. (CD-editors-80)
3. The answer is a list of `Location` values: one for each declaration of the target. A function declared in two disjoint `#if` branches (`../language/types-and-checking.md`, section 2.4) gives both, in source order. So does a name that two such branches import from different modules (`../language/interop.md`, section 7.3, rule 2), by the path of the file and then in source order. Hover, completion and signature help show the first declaration of the name: the two have one signature.

### 3.6 Signature help

`textDocument/signatureHelp` calls `canoa_ide::signature_help(s, file, o)`. When the callee of the call is a foreign value, the request goes to the engine (section 4.6).

1. Find the innermost `CallExpr` whose argument list holds `o`: `o` is after its `(` and at or before its `)`, or the `)` is missing. With none, the answer is `null`.
2. The callee resolves by `res` to a declaration or a local of function type. With neither, the answer is `null`.
3. The label is the head of the function (section 3.1), or for a value of function type the text of its type. `params` are the spans, inside the label, of the parameters, `self` left out. Each becomes the `label` of a `ParameterInformation` as `[start, end]` offsets in the label, counted in the position encoding of section 2.7.
4. The active parameter is the number of top-level commas of the argument list before `o`. A `...` parameter stays active for every later argument. An index past the last parameter is sent as it is, and the client then marks no parameter. The **argument count** is the active parameter plus 1 (section 4.7).
5. The answer has one signature, because Canoa has no overloads; `activeSignature` is 0, and `activeParameter` stands in the `SignatureHelp`. The documentation of the signature is the doc comment of the declaration, as Markdown. (CD-editors-21)

### 3.7 Document symbols

`textDocument/documentSymbol` calls `canoa_ide::symbols(s, file)` and answers a tree of `DocumentSymbol` values (CD-editors-22):

| Item | `kind` | `children` |
| --- | --- | --- |
| `fn`, `extern fn` | 12 (Function); 6 (Method) inside `impl` | none |
| `type` with a record type | 23 (Struct) | its fields, 8 (Field) |
| `type` alias, `extern type` | 26 (TypeParameter) for an alias; 5 (Class) for an `extern type` | none |
| `enum` | 10 (Enum) | its variants, 22 (EnumMember) |
| `impl` | 5 (Class), with the name `impl Name` | its functions and constants |
| `const` | 14 (Constant) | none |
| `let` | 13 (Variable) | none |
| `test` | 12 (Function), with the name `test "<name>"` | none |

`range` is the span of the item, its doc comment and attributes included; `selectionRange` is the span of its name: the type name after `impl` for an `impl`, the string literal for a `test`. A field and a variant have no children; the payload fields of a variant are not symbols. An item inside an `#if` branch appears at the level of the branch; the branch is not a symbol. Imports and raw blocks are not symbols. The order is the source order.

### 3.8 Formatting

`textDocument/formatting` calls `canoa_ide::format(s, file)`, which runs `canoa_fmt::format` (`architecture.md`, section 4.4; `../language/grammar.md`, section 10). (CD-editors-23)

1. When the file has a syntax error, the answer is `null`: the formatter never guesses (TOOL6; `../language/grammar.md`, section 10.6, rule 1). The syntax error is already in tier 1.
2. Otherwise the answer is one `TextEdit` that turns the old text `A` into the formatted text `B`. When they are equal, the answer is the empty list. Else let `p` be the length in bytes of the longest common prefix of `A` and `B`, moved back to the start of the scalar that holds it; let `s` be the length of the longest common suffix that is at most `min(len(A), len(B)) − p`, made shorter until `len(A) − s` is a scalar border. The edit replaces the range `[p, len(A) − s)` of `A` with `B[p .. len(B) − s]`; the range is converted by section 2.7 on the text `A`.
3. The options of the request (`tabSize`, `insertSpaces`) are not read: the format has no options (`../language/grammar.md`, section 10).
4. Range formatting and formatting on type are not offered.

A loose file is formatted by the same rules from `canoa_syntax::parse` of its text.

### 3.9 Code actions

`textDocument/codeAction` answers these actions (TOOL7; `../language/diagnostics.md`, section 4.1, rule 7; `../language/typescript-forms.md`, section 2.7, CD-tsforms-9):

**The filter.** The request can carry `context.only`, a list of kinds. A kind `k` passes an entry `e` of the list when `k` equals `e` or starts with `e` followed by `.` (LSP 3.17), so `source.fixAll.canoa` passes `source`, `source.fixAll` and `source.fixAll.canoa`, and `quickfix` passes `quickfix`. With no `only`, every kind passes. VS Code sends `only: ["source.fixAll.canoa"]` for the `codeActionsOnSave` of section 6.2.

1. **Quick fixes**, when the kind `quickfix` passes. `canoa_ide::code_actions(s, file, span)` with the span of the range of the request gives the fixes of the tier-1 diagnostics whose primary span meets the range (two spans `[a, b)` and `[c, d)` meet when `a <= d` and `c <= b`), and the server adds the fixes of the diagnostics of the current tier-2 result of the file (section 2.6, rule 5) whose span meets it. Each fix is one action: `title` is the title of the fix, `kind` is `quickfix`, `diagnostics` is the one diagnostic of the fix, `isPreferred` is true for a safe fix, and `edit` is a `WorkspaceEdit` with `changes` for each file of its edits. Every fix is offered, safe or not (`../language/diagnostics.md`, section 4.1, rule 7). The fixes of the rows of SYN14 are among them.
   **A missing name.** A diagnostic that says that a name, a type, a member, a variant or a field does not exist gets fixes from the completion list at its place (section 3.3): "Import `x` from "./a"" for each module that exports exactly this name, else "Change to `x`" for at most three names that are near it: the same letters in another case, or at most two letters added, dropped, changed or swapped. `isPreferred` is true when there is only one. They are not safe fixes, so "fix all" never applies them. (CD-editors-68)
2. **Fix all**, when the kind `source.fixAll.canoa` passes. The server adds the action `source.fixAll.canoa` with the title "Apply all safe fixes" when the tier-1 diagnostics of the file have at least one safe fix. Its `edit` comes from the rounds of `../language/typescript-forms.md`, section 2.7, steps 2 to 6, on this one file, in memory: the server makes a copy of the workspace with `Workspace::fork`, applies the edits of each round to the text of the file with `set_text` on the copy, and takes a snapshot of the copy for the next round. A fix with an edit in another file is skipped. At the end it drops the copy and answers one `TextEdit` from the first text to the last, made as in section 3.8, rule 2. The workspace of the server never changes. (CD-editors-24)
3. A loose file has no code actions.

The copy shares the slots of the workspace (each is an `Arc`); a round makes new slots only for the one file. The copy is `Workspace::fork` (`architecture.md`, section 12.2, CD-architecture-66).

### 3.10 References and rename

References, rename and semantic tokens read one index of names: for each entry of `SourceIndex::occurrences`, its role and its **name**, the one thing that it names. The index comes from the checker, never from the text (TOOL7).

**One name.** Two occurrences have the same name when they name the same local, declaration, field, variant, payload field, type parameter, module, label or foreign name. These cases need a rule (CD-editors-56):

- The declarations of one name in branches of `#if` that exclude each other are one name. So are the declarations of different modules that one file binds to one name by the imports of such branches (`../language/interop.md`, section 7.3, rule 2): a rename changes all that have the text of the name.
- The type parameters after `impl` are the type parameters of the type: an `impl` writes the same names.
- An inline record type has no declaration. A field of it is the field with that name of each equal type, and of each instance of a generic type that it goes through, in the whole build unit.
- An import alias and the exported name are one name with two texts.
- A quoted entry name `"id"` of a record literal that lists variants (`../language/types-and-checking.md`, section 5.5) is the variant `id`: its place is the text inside the quotes. A quoted name that no variant has is text, not a name.
- A value that takes a marked variant (section 5.4 there) keeps its own name; the variant is not written, so it has no place.
- A shorthand `{ a }`, in a value or in a pattern, holds two names in one span: the field and the value.

**References.** `textDocument/references` answers the places of the name at the position in every file of the build unit, in the order of the paths and the places. `context.includeDeclaration: false` leaves out the declaration. On a shorthand it answers the places of both names. A member of a foreign value has no references. `textDocument/documentHighlight` answers the same places in the file of the request, with no kind. When other root packages of the server hold the file (section 2.2, rule 6), their places are added, each place once.

**Rename.** `textDocument/prepareRename` answers the range and the text of the name, `null` where no name is, or the error of rules 4 and 5. `textDocument/rename` works by these rules (CD-editors-57, CD-editors-58):

1. **The edit** changes each occurrence whose text is the text at the position. So a rename of an exported name keeps the aliases of the other files, and `import { a as b }` changes to `import { c as b }`.
2. **An alias** changes only in its file. On a name of an alias the rename changes the alias, not the export.
3. **A shorthand** keeps the name that does not change: a rename of the value `a` to `b` writes `{ a: b }`, and a rename of the field `a` to `b` writes `{ b: a }`. On a shorthand itself, the rename is that of the value.
4. **Names that no rename changes**: a name of Canoa (the prelude, `std:`, a primitive type, the members that every enum has); a name of a foreign module with no alias, and a member of a foreign value; `main` of the entry module; an `extern fn` with no target text for some target, whose name is the native name.
5. **A name with no meaning** because of an error is not renamed. The rename also stops when an occurrence with the same text has no meaning, or when a syntax error hides one, because it could be the same name.
6. **The new name** is one identifier. For a field, a variant, a payload field and a method it can be a keyword (SYN4, "Field and member names").
7. **Target text** is never changed. A rename stops when raw text, an attribute or the text of an `extern` declaration holds the old or the new name as a word, compared without `_` and without case, because the names change their case for a target (MOD5). For a parameter and a type parameter only the text of their own declaration counts, and a local is not in any text. The entries of an `extern type` do not count for the type itself.
8. **The proof.** The server applies the edits to a `Workspace::fork` and builds it. It answers the edits only when that build has no new error and each occurrence of each file names the same thing as before. So a name that would collide, that would hide another name or that another name would hide gives an error, in any scope and any file. The workspace of the server never changes.
9. **Packages.** A rename changes files of the root package only. A name of a dependency package is an error that names the file: rename it in its own package. A rename there also runs in every other root package of the server that holds the file, by the same rules, and the answer holds the edits of all of them; an error in one of them is the answer. A project that is not open in the editor is not changed.

A refusal is the error `RequestFailed` (-32803) with a message that says the reason and the place. The edit has `documentChanges` with the version of each open document, `null` for a file that is not open, when the client announces `workspace.workspaceEdit.documentChanges`, and `changes` in every other case.

A rename changes the Canoa sources. Three things outside them follow the new name, and the server does not show or change them: text that a program makes from a name (the JSON of a record, the printed form of a value), the native name of a `public` declaration, and hand-written files of a target that import the module.

### 3.11 Semantic tokens

`textDocument/semanticTokens/full` gives one token for each name that has a meaning, in the coding of LSP 3.17. The grammar of the editor colors all other text, so keywords, literals, comments and target text have no token. A label and a name with an error have none. A shorthand has the token of its value. (CD-editors-59)

The legend holds only names that LSP 3.17 defines, in this order:

| Type | What it marks |
| --- | --- |
| `namespace` | a module, an `impl` with no type |
| `type` | a record type, an `extern type`, a primitive type, an interface of the prelude |
| `enum` | an `enum` |
| `typeParameter` | a type parameter |
| `parameter` | a parameter of a function or a lambda |
| `variable` | any other local, a top-level `const` or `let`, a foreign value |
| `property` | a field, a payload field, `raw` of an enum, a member of a foreign value |
| `enumMember` | a variant |
| `function` | a function of a module |
| `method` | a function of an `impl` |

| Modifier | When |
| --- | --- |
| `declaration` | the occurrence declares the name |
| `readonly` | a `const`, a parameter that the function cannot change, a loop variable that does not change the element |
| `defaultLibrary` | a name of the prelude, of `std:` or a primitive type |

### 3.12 Inlay hints

`textDocument/inlayHint` answers the hints whose place is in the range of the request (CD-editors-60):

1. **Types** (kind `Type`): `: T` after a name that has no written type: a `const` or a `let`, a loop variable, a parameter of a lambda, a name in a pattern of `match`. There is none when the first value is a literal or a template, when a record pattern or a pattern with `|` declares the name, and when the type holds an error or a foreign value.
2. **Parameter names** (kind `Parameter`): `name:` before an argument that does not say what it is: a literal, a template, an array, a record or a lambda. It works for a call of a function by its name and for a variant with a payload. The first argument of a `...` parameter gets `...name:`. There is none after a spread argument, and none for a function of Canoa with one parameter, such as `print`.
3. **Copies** (no kind): `copy` before each expression that `canoa check --copies` lists (VAL9), with the reason as its tooltip. A copy that only some build configurations make has them in the tooltip. The copies come from the tier-2 job, so a pull gives them only while its result is current (section 2.6, rule 5).

The hints have no setting in Canoa: the editor turns them on and off.

### 3.13 Features after 0.1 [next]

Pushed diagnostics for clients without pull (section 2.6).

### 3.14 Go to type definition

`textDocument/typeDefinition` answers the places of the declarations that the type of the name at the position names. An optional, an array, a map and the other types of the prelude give the types inside them, and a function gives those of its result: for `users: Map<string, User>` the place is `User`. A type name gives its own declaration. A type with no declaration in the project, such as `int`, gives the empty list. (CD-editors-69)

### 3.15 Folding and selection

Both read the tree only, so they work in a file with an error and in a loose file. (CD-editors-70)

`textDocument/foldingRange` folds what is between two brackets on different lines, up to the line before the closing bracket; raw text of several lines; a list of imports (kind `imports`); a comment of several lines and a run of `//` lines (kind `comment`); and what is between `// #region` and `// #endregion` (kind `region`).

`textDocument/selectionRange` answers for each position the word, then each larger node of the tree that holds it, up to the file.

### 3.16 Symbols of the project

`workspace/symbol` answers the symbols of section 3.7 of every file of every root package whose name has the letters of the query in their order, in any case; the empty query gives all. Names that start with the query come first, then the order is by name and by path, and a root package gives at most 1,000, or all when the query starts with `test "`. `containerName` is the module, or the declaration that holds the symbol. The name of a test is `test "<name>"`. (CD-editors-71)

### 3.17 Files that move

`workspace/willRenameFiles` answers a `WorkspaceEdit` that keeps every import: the relative imports and re-exports of a file that moves, and each import that names it, in every root package that holds one of the two files, also through the name of a package. A folder moves all files below it. A specifier that was written with its extension keeps it, and a specifier whose meaning does not change is not touched. An import of a native file by its relative path (`ts:./x`, `../language/interop.md`, section 5.1) follows both the module and the native file. A module that moves into another package gets no edits, because its package has to declare the dependency. The edits use the old URIs, because the client applies them before the move. (CD-editors-72)

### 3.18 The names of other languages

Canoa does not read the types of another language (FFI4), so `canoa_ide` only says which names a place takes: `Completions::foreign` holds the target, the range that a name replaces, and one of the questions of this table. `canoa_host::Packages` answers from the files on the disk, and the engine of section 4 answers for `ts`. (CD-editors-76)

| Where `o` stands | The names |
| --- | --- |
| in a specifier, after `ts:`, `rust:`, `swift:` or `kotlin:` | the modules of the target; an item replaces the text after the prefix |
| in the braces of an import from such a module | the names that the module exports and the braces do not list |
| after `as` | the imported `ts:` names, before the types of Canoa; after `m.`, with `import * as m`, the types of `m` |
| after the `.` of a name of `import * as` | the values of the module |
| in a raw text, at a word with no `.` or `::` before it | the names that the text declares before `o` with `let`, `const`, `var` or `val`; the parameters of the function; the imports of the target; the names that every file of the target has, and for Swift those of each imported module |
| in a raw text of `ts`, at a key of an object literal | the fields of its type: the engine answers at the real place, as in section 4.4 |
| in a raw text, after `Type::`, `Type.`, or `module::` | the members of the type itself (`HashMap::new`), or the names of the module |
| in a raw text, after another value and a `.`: a local, the variable of a loop, the parameter of a lambda, a literal, a call, an index | the members of its type, when the declarations tell it (below) |
| in a raw text, after a parameter and a `.` | the members of a value of its type: the type that the entry of its `extern type` names; and for a `string` or an array the type of the target (`String` and `MutableList` for `kotlin`) |

**The sources.** No tool of the target runs, and nothing is downloaded: a package that is not on the disk has no names.

| Target | Modules | Names and members |
| --- | --- | --- |
| `ts` | the dependencies of `package.json` with the paths of their `exports`; the `node:` modules of `@types/node`; the files next to the module, one folder at a time; `ts:global` | the engine. The global types come from the `lib` files of the package `typescript`, because the engine gives only the global values; those of the DOM only when a `tsconfig.json` has them |
| `rust` | `std`, `core`, `alloc`, `crate`, and the dependencies of `Cargo.toml` in the versions of `Cargo.lock` | the public items in the sources of Cargo and of the Rust toolchain. With no component `rust-src`, those of `std` come from the HTML documentation of the toolchain |
| `swift` | the modules of the toolchain, of the folder `Sources`, and of the packages in `.build/checkouts` | the `.swiftinterface` files and the sources; for a module of the toolchain with neither, the type names of its library, with no members |
| `kotlin` | the packages of the JDK or of `android.jar`, of the Kotlin library, and of the dependencies in the Gradle cache | the class files, with the visibility and the names that their `kotlin.Metadata` gives each function and property: an `internal` one is left out, as is one that Kotlin refuses because it is deprecated, and `sumOfInt` is `sumOf`; a private method with the annotation `kotlin.internal.InlineOnly`, as `println` and `let`, counts as public. The types that the compiler of Kotlin knows and that no class file holds, as `String` and `List`, come from the `.kotlin_builtins` files of the standard library; a list or a map of Java has their members too, `size` in place of `size()`, except where the program writes the type as `java.util.List`; and a type of Kotlin has the members of Java that its compiler adds, as `computeIfAbsent` of a `MutableMap`. The members of a value end with the extensions of its type and of the types above it, the nearest first (the metadata names the type, so a `List` has no `sort`, which is for a `MutableList`), from the packages that every file has: `kotlin`, and its `annotation`, `collections`, `comparisons`, `io`, `jvm`, `ranges`, `sequences` and `text`; the names of every file are those of the same packages and of `java.lang`. (CD-editors-82) The extensions that the file imports from other packages follow, with the names that the imports give them. An extension of `Iterable<Int>` is one of a value whose type names the item `Int`, or an item that the compiler of Kotlin does not know itself; the items of an `int[]`, `float[]`, `bool[]` and `string[]` are `Long`, `Double`, `Boolean` and `String`. A class of Kotlin has heads with the type parameters, the names of the parameters and the function types of the metadata, `= ...` for a default value; a class of Java has the types of its class file. Functions that have one name in the class file are told apart by their descriptors. An extension that a companion object declares, as `seconds` of `Duration.Companion`, comes with its import only. The static methods of a value class, as `plus-WZ4Q5Ns` of `UInt`, are its members. (CD-editors-83) A constant, as `PI` of `kotlin.math`, is a field with no getter, and its head comes from the metadata too: `val MAX_VALUE: UInt`. A type alias, as `Exception`, stands for its class. The class that holds the functions of a file can have any name, as `Okio` of `okio.buffer` (`@file:JvmName`): the metadata says that it is one. The release of the JDK that counts in `ct.sym` is the last one with a class. In the comparison of the items, `Int?` and `*` are no item of an extension whose item cannot be null, a `List<Int>` is no `Int`, a `Pair` is no `List`, and a type parameter counts as its bound: a list of lists has no `sorted`. (CD-editors-84) |

**The files of the package.** A module can import a hand-written file by a relative path (`../language/interop.md`, section 5.1, rules 4 and 7). For each target, a specifier that starts with `.` offers the folders and the files with the extension of the target, one folder at a time, and an empty one offers `./` and `../` too. The path is one from the Canoa file. The names, the members, the hover and the definition of such a file are those of the table, with these differences:

- In Rust the file is the root of a crate of its own: its `pub` items, and the `pub` fields of a struct.
- In Swift the file is in the module of the program, so its `internal` declarations count, and only `private` and `fileprivate` ones do not. The types that its declarations name can come from the modules that it imports.
- In Kotlin there is no class file, so the server reads the source: the declarations that are not `private` or `protected`, the properties of a constructor, the companion object, the constants of an `enum class`, the types inside a type, a `typealias`, the extensions, and the members of the types above. The names of its types come from its imports. The value `val a = Clock(1)` has the type `Clock`; any other value has the type that its declaration writes, or none.
- In TypeScript the engine answers. When it does not run, the names that the file exports still have suggestions, a hover and a definition: `export` at the start of a line, and `export { a, b as c }`, but not `export *`. The members, and the names that every file has, need the engine.

The server reads the file on the disk, so an edit counts after the file is saved. (CD-editors-99)

In `extern fn … from "./file"`, the path has suggestions: the files of every target next to the module, with no extension, and the folders. Files whose names differ only in case, `_`, `-` and spaces have one suggestion, but each TypeScript file has its own. The definition at the name of the function or at the path gives the function in the file of each target that uses it, or the start of a file that does not declare it. `../language/interop.md`, section 3.11 gives the form. (CD-editors-100)

What a source file, an interface file or the list of an archive gave is kept until the time of change of the file differs. The list of the archives of a Kotlin project and the names that every file has come from many files, so they are read again after 10 seconds at most. The readers are scanners, not compilers: a declaration that a macro makes (except one of `name!()` with `macro_rules! name { () => { … } }`, the form of the crate `serde`) and a type that only an inference over the whole text finds are not known, and such a place has no names. The readers have limits, so that no package can stop the server: 200 brackets inside each other in a source, 50 in an annotation, and 24 re-exports of re-exports. In a comment and in a string of a raw text there are none.

**The type of a value.** The text before the `.` is read back to the start of the value: a parameter, a local, a type, a function, or a literal. The last declaration of a name whose block is still open counts: a local, the variable of a loop, the parameter of a function or of a lambda, the variable of a `catch`, or a name in a pattern, `(a, b)`, `Some(a)` or `Ok(a)`. It has the type that its declaration writes, or else that of its value. A declaration in a form that the reader does not know hides the older ones and gives no names. `if let x`, `guard let x` and `let Some(x)` take the value out of an optional one. The variable of a loop has the type of the items, and that of `0..n` the type of `n`; the parameter of a lambda, also `it` and `$0`, has the type that the function which takes the lambda writes at its place.

Then each member, call and index gives the type that the head of its declaration writes. The type parameters stand for the type arguments of the value, or for those that the text writes: `get` of a `HashMap<String, File>` gives an `Option<&File>`, and `mutableListOf<File>()` a list of files. Of functions with one name, those of the nearest type with the number of the arguments count, and they must give one type: `Math.abs(x)` has no names. In Rust the names of a head are looked for in the module of the declaration, through its imports and its type aliases; a member that a `Deref` gives has the type of the target; and the reader knows the traits `Iterator` and `IntoIterator`, `ToString`, the calls `from`, `default` and `clone`, and `.await`. In Swift a type has the members of its protocols. In Kotlin and in Swift an optional value has the names of what it holds, and the program writes `?.` for them.

A sum, a difference, a product, a quotient and a rest of two numbers have the type that the language gives them: that of both in Rust and in Swift, where a number with no type of its own takes that of the other one, and the wider one in Kotlin; `+` of texts gives a text, and of two arrays of Swift an array. A comparison, `&&`, `||` and `!` give a truth value, also with `null` and with a range after `in` (`!` not in Rust, where a number has it too), and `as` the type that it names. An `if`, a `match`, a `when`, a `switch` and `a ? b : c` have the type of their branches, when each branch has the same one; a branch that leaves its place, as `return` or `panic!`, does not count, and `null` makes the value optional. A shift has the type of its left side, and `&`, `|` and `^` of two numbers that of both. The other operators, and a type with operators of its own, give no names. In a pattern of Rust or Swift, a part of `(a, b)` has the type of `a` or `b`. (CD-editors-86) A name in the braces of a pattern of Rust, as `Point { x, y }`, hides the older ones in every place that takes a pattern: a `let`, also with its type, an `if let`, an arm, a loop and the parameters of a closure. It has no names, since the text does not tell the types of the fields. A character of Rust or Kotlin that is a mark, as `'{'` or `'"'`, is a character and opens nothing. (CD-editors-87) A name in the braces of a pattern of Rust hides the older ones in the parameters of a function too, and the parameters of a closure can stand on lines of their own. (CD-editors-88) The parameters of a closure of Rust hide the older names at any length. A name in a list of more than 2,000 characters has no suggestions. (CD-editors-89) A closure of Rust ends at the comma after its value, too: `f(|x| x, …` and the next arm of a `match` see the older names. A closure whose parameters have no last bar takes none of the next closure. (CD-editors-90) A name in the condition of an arm of a `match` in Rust is a use, `A if x => x`, and its pattern and its condition can stand on lines of their own. The names of `if let` in the condition last until the arm ends. (CD-editors-91) An `if` in the value of an arm of a `match` in Rust is not the condition of the next arm, also after `match`, a label or `..`: `A => match if a { b } else { c } { _ => 1 }, B(x) => x`. (CD-editors-92) In an arm of a `match` in Rust, a block in the condition can go on with any sign, `A if { a } | x => x`, and a pattern can end in types, `A::<u8> if x`, or in a comma, `Some(x,)`. A `|` before the first pattern starts no closure. (CD-editors-93) A closure in Rust can be the value of a field, `Point { x: |a| b }`. (CD-editors-94) A name in a pattern with a type has its part of the type, in a closure, a function and a `let`, also over lines: `|(a, b): (u8, f64)| b`. A part `[String: [Int]]` of a tuple in Swift is a dictionary, and a type with a raw pointer in Rust gives the pattern no names. A type of more than 2,000 characters or of more than 100 different words has none. (CD-editors-95) In raw Rust, a closure on the line after the block of a statement, or after an attribute, has its own parameters: `if a { }`, and then `|b| b`. A field of a pattern that starts with a bar starts no closure: `Foo { a: | A(v), b: | B | C }`. (CD-editors-96) The places of a raw text that declare a type are found once for each question, so a type with many words stays fast, and a type that the text declares has no names of a package, however far its declaration is. (CD-editors-97) In raw Rust, the names that a `use` takes come from its path, also with braces, with `as` and over lines: after `use std::path::{Path, PathBuf};`, `PathBuf` is that of `std::path`. They are nearer than an import of the file, and one of a module that is not known has no names. A `use` is for the whole block that has it, and not for a value from outside that block. (CD-editors-98)

A value whose type no declaration writes, as a macro other than `vec!` and `format!`, a whole number of Rust with no suffix, whose type comes from its use, a list of parameters as `vararg`, a type that the text itself declares, and a type parameter that only the arguments of a call or the result of a lambda fix, has no names: none is better than a wrong one. A list whose items are not known, as that of `map { }`, has the functions for any list. One question reads at most 12 locals that name each other, 40 steps, 40 brackets around a value, 1000 places of one name, 40 branches, 5 of them inside each other or in one chain of `else if`, and 150 values and steps in all. (CD-editors-85, CD-editors-86)

**Hover and definition.** They ask the same question at the end of a written name, and take the answer with that name: a specifier, an imported name in its import and in the code, or a word of a raw text. A hover shows the head of the declaration in a fence with the word of the target, the module of an imported name, and the comments `///` or `/** … */` before the declaration. In an import, the entry that holds the place gives the name. A parameter or a local of a raw text, read outside its comments and strings, hides the names of the target, and an imported name hides those that every file has. A definition gives the declaration in the source file of the Rust crate or the Swift package, and for a Rust module the start of its file. A name of Kotlin has the place in the source of its class: `lib/src.zip` of the JDK, `android-stubs-src.jar` of the Android platform, or the `-sources.jar` that Gradle has in its cache beside the library (an editor for Kotlin asks Gradle for it). The standard library also has its sources in each compiler of Kotlin: that on the `PATH`, of SDKMAN, or of an IDE of JetBrains. All the files of the archive with the name of the source file and the package of the class are read, 8 MB at most, and the first that declares the name counts; when none does, the definition is the type, with no comment. The server writes the one file to the cache folder of the user, `canoa/sources/<archive>/…` below `$XDG_CACHE_HOME`, `~/.cache`, `~/Library/Caches` or `%LOCALAPPDATA%`, so that the editor can open it; with no such archive, the definition is in a file `<class>.kt` that the server writes there, with the heads of the declarations of the class or of the file, and those of the companion object, and the first line says that it is no source. (CD-editors-84) The hover shows each head of an overloaded name, ten at most, and the definition goes to the first one. (CD-editors-81) For `ts` the engine answers (section 4.6), and for a file of the package this section when the engine does not run. (CD-editors-80, CD-editors-99)

**The requests.** `:` and `/` ask for a list in a specifier, and `:` also after `::` in a raw text; for these two characters every other place answers the empty list. The items of this section have no `data`, their `detail` is the head of the declaration, and they stand after the names of the Canoa file. (CD-editors-77)

## 4. The TypeScript engine [0.1, step M7]

The engine gives hover, completion and signature help on foreign values and inside raw `ts` text (TOOL7, TOOL8; FFI5a, the editor part; `../language/interop.md`, section 6.12). This section is the module `engine` of `canoa_lsp` (`architecture.md`, section 13.2, rule 5, CD-architecture-39).

### 4.1 The stage and the fallback

1. The engine is step M7, the last step of 0.1. It is not a gate of the release (ROAD). Its gate is the gate of M7: a scripted session over stdio gets a completion after `document.` and a hover on a member of an npm type, at Canoa positions, on the oldest supported `tsc` from 7.0 and on the newest (section 5).
2. Lab L4, the first task of M5, fixes the interface of the client and measures its size on 7.0 and on 7.1 (ROAD). Sections 4.3 and 4.7 are the interface that L4 tests. The forms of 7.0 in section 4.7 were run on `tsc` 7.0.2; the forms of 7.1 are read from the source of 7.1.1-rc (evidence `canoa-specs/survey/research-ts-types.md`, section 3.4). When L4 measures a form of 7.1 that differs, the measured form replaces the form of section 4.7 before M7 starts, and nothing else in this chapter changes.
3. **The fallback** (`../language/interop.md`, section 6.12, rule 5; FFI5a; ROAD, L4). When L4 shows that the API cannot be used, or when M7 is not done at the release, sections 4.2 to 4.8 move to **[next]**, and 0.1 ships with the check of `../language/interop.md`, section 6.7 alone. Then:
   - the module `engine` is not built, and the server starts no child process;
   - no position is a foreign position: a request at a foreign place is answered by Canoa itself (section 3). A hover on a foreign value shows the head line with the type `{foreign}`; completion after the `.` of a foreign value offers nothing; signature help on a foreign callee answers `null`;
   - the errors of foreign values come from stage B on save, at tier 2 (section 2.6, rule 6), as in `canoa check`.

   No other part of this chapter depends on the engine.

### 4.2 Finding and starting the engine

The server keeps at most one engine for each root package. For a root package `R`:

1. **The `tsc` of the project.** Find the package `typescript` from the folder of the `canoa.json` of `R` upwards in `node_modules`, take its real path, and read its version, by `../language/interop.md`, section 12.1, rule 1. For a version from 7.0, resolve `@typescript/typescript-<platform>-<arch>` from the folder of the `typescript` package and take its file `lib/tsc` (`lib/tsc.exe` on Windows).
2. **When the engine is on.** All of these hold: `R` has the target `ts`; the package `typescript` exists; its major and minor version is a row of the table of supported versions of TOOL9 from 7.0 and has a wire form in section 4.7 (7.0 and 7.1 in 0.1); the file of rule 1 exists.
3. **When it is off,** the server sends one `window/showMessage` of type Info for `R`, the first time a request stands at a foreign place of a file of `R` (TOOL7: "the server says so one time"), with the first text that applies (CD-editors-25):
   - no package `typescript`: "The project has no `typescript` package, so Canoa gives no suggestions on TypeScript values.";
   - a version older than 7.0: "TypeScript `<version>` has no editor API. Suggestions on TypeScript values need `typescript` 7.0 or later.";
   - a version from 7.0 that is not in the table: "TypeScript `<version>` is not a supported version for suggestions: `<versions>`.";
   - no platform package: "`typescript` `<version>` needs the package `@typescript/typescript-<platform>-<arch>`."

   A root package without the target `ts` gets no message.
4. **When it starts.** The engine of `R` starts when the first stage-B job of `R` has written the check folder, because the engine reads that folder (`../language/interop.md`, section 6.12, rule 1). Before that, a request at a foreign place of `R` gets the answer of Canoa (section 4.1, rule 3). (CD-editors-26)
5. **The command.** `<tsc> --api --async --cwd <the folder of the canoa.json of R>`, started with `canoa_host::Child::start` (`architecture.md`, section 13.2, rule 5). The server never passes `--runExternalCode`: with it the engine would start programs that the `tsconfig.json` names (evidence `canoa-specs/survey/research-ts-types.md`, section 9.2).
6. **The handshake.** The client sends `initialize`, then opens the project of `.canoa/check/ts/tsconfig.json` of `R` (section 4.7). That file extends the project's own `tsconfig.json` (`../language/interop.md`, section 12.2), so the engine sees the options of the project.
7. **The life.** The engine lives until the server ends or the engine fails (section 4.8). A question past its time limit does not stop the engine: the server drops its late answer, and the engine stays on (section 4.3). When the loop ends, at `exit` or when the input ends before `exit` (section 2.1, rule 4), the server stops each engine with `Engine::stop`, which calls `Child::stop` (`architecture.md`, section 13): it closes the standard input of the child, waits, and then kills it. All engines share one wait of 1 second, counted from the end of the loop: each call gets the time that is left, so the end takes at most 1 second, however many engines run. Then the process ends. A broken engine is stopped with no wait (section 4.8), because the loop never waits for the engine (section 2.3).

### 4.3 The client interface

```rust
// crates/canoa_lsp/src/engine.rs (the interface of the engine client; step M7)
use std::path::PathBuf;
use std::sync::{mpsc::Sender, Arc};
use std::time::{Duration, Instant};

use canoa_host::{Child, HostError};
use lsp_server::RequestId;

/// The wire form of one minor version of `tsc --api` (section 4.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wire { V7_0, V7_1 }

/// A position in a file of the check folder: its absolute path and a UTF-16 offset from the start of the file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnginePos { pub file: PathBuf, pub utf16: u32 }

/// One question of the server (section 4.6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    Hover(EnginePos),
    Completion(EnginePos),
    /// The position is the last character of the callee of the call.
    Signature(EnginePos),
}

/// One entry of `getCompletionsAtPosition`. `kind` is a number of the LSP `CompletionItemKind` (measured on 7.0.2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EngineItem { pub name: String, pub kind: u32, pub sort: String }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    Hover { type_text: String, doc: String },
    Completion(Vec<EngineItem>),
    Signature { labels: Vec<String>, doc: String },
    /// The engine had no answer, or a call failed.
    Nothing,
}

/// The engine of one root package. Its private fields also hold the handles of its snapshot and project
/// and the questions in progress; they are not shown here.
pub struct Engine { child: Child, wire: Wire, next_id: u64 }

impl Engine {
    /// Starts `<tsc> --api --async --cwd <root>`, sends `initialize`, and opens
    /// `<root>/.canoa/check/ts/tsconfig.json`. Frames go to `events`.
    pub fn start(tsc: PathBuf, root: PathBuf, wire: Wire, events: Sender<Event>) -> Result<Engine, HostError> { todo!() }
    /// Tells the engine that the server wrote these files of the check folder, with these texts.
    pub fn changed(&mut self, files: &[(PathBuf, Arc<str>)]) { todo!() }
    /// Sends the first call of a question. The answer comes later from `on_frame`.
    pub fn ask(&mut self, waiting: RequestId, ask: Ask) { todo!() }
    /// Reads one frame of the engine. Returns the answer of a question when its last call is answered.
    pub fn on_frame(&mut self, frame: &[u8]) -> Option<(RequestId, Answer)> { todo!() }
    /// The questions that wait, with the time at which each was asked.
    pub fn waiting(&self) -> Vec<(RequestId, Instant)> { todo!() }
    /// Closes the standard input of the child, waits at most `wait`, then kills it (`Child::stop`; section 4.2, rule 7).
    pub fn stop(self, wait: Duration) { todo!() }
}

/// A UTF-8 offset of `text` as a UTF-16 offset.
pub fn to_utf16(text: &str, offset: u32) -> u32 {
    text[..offset as usize].encode_utf16().count() as u32
}

/// A UTF-16 offset of `text` as a UTF-8 offset. An offset inside a surrogate pair gives the offset after the pair;
/// an offset past the end gives the end.
pub fn from_utf16(text: &str, units: u32) -> u32 {
    let mut seen = 0;
    for (i, c) in text.char_indices() {
        if seen >= units {
            return i as u32;
        }
        seen += c.len_utf16() as u32;
    }
    text.len() as u32
}
```

`Event` is the event of the loop (section 2.3). `canoa_host` knows only frames; every method name and field of the protocol lives in this module (`architecture.md`, CD-architecture-39). A question is a short list of calls (section 4.7). `ask` sends the first call; `on_frame` takes each answer, sends the next call, and returns the `Answer` after the last one. The loop never waits for the engine (TOOL7).

**The time limit.** A question that has no answer 2 seconds after `ask` is answered to the editor with the answer of Canoa (section 4.1, rule 3), and its late answer is dropped. The loop computes its wait of section 2.3, point 2, as the smaller of 100 ms and the time to the next limit. (CD-editors-27)

### 4.4 The files that the engine sees

The engine reads only the check folder of its root package (`../language/interop.md`, section 6.12, rule 1). A stage-B job writes the whole folder: the generated file of each module, the runtime file, the copies of the hand-written TypeScript files and `tsconfig.json` (`../language/interop.md`, section 12.2). The server keeps, for each file that it wrote there itself since the last job, the `OutputFile` (its text and its span map, `architecture.md`, section 14.1) and the Canoa text that it was made from, and the `WritePlan` that it applied last to the folder. When a stage-B job of `R` ends and the engine of `R` runs, the server calls `Engine::changed` with the files that the job wrote.

Before a question about a file `F` of the root package `R`, the server makes the folder hold the generated file of the current text of `F` (CD-editors-28):

1. When a stage-B job of `R` runs, the server asks nothing; the request gets the answer of Canoa.
2. When the generated file of `F` was made from the current text of `F`, go to step 5.
3. When tier 1 of `F` has an error, the file has no output (`architecture.md`, section 12.4, CD-architecture-32). The server then writes the body `{trap("")}` in place of the body of each function that has an error and does not hold `o`, with spaces up to the old length, so no offset changes. When an error is left, it asks nothing, and the request gets the answer of Canoa. (CD-editors-79)
4. Build `F` with `Files::One(F)` and the goal and options of stage B (section 2.6, rule 6: `Goal::Emit` for the target `ts`, `--debug`, the `platform` of `canoa.json`, `EmitOptions::check_layout`), and with `EmitOptions::unused_items`, because the user asks about a private function before anything calls it. Write the `OutputFile` of `F` to its path in the check folder with `canoa_host::apply` (`architecture.md`, section 13.1, rule 4) and a `WritePlan` that the server makes itself: `write` holds that one file, `remove` is empty, `fresh` is empty, `tool_folder` is true, and `manifest` is the manifest of the last plan applied to the folder with the new hash of that file. `plan_writes` is not used here: with one output it would remove every other generated file of the folder. Then call `Engine::changed` with the file.
5. Map the position (section 4.5) and call `Engine::ask`.

**The probe.** A completion right after `.` or `?.` has no member name yet, so the text has a syntax error, and step 3 would stop it. For such a completion the server uses the text of `F` with the **probe word** `x` inserted at `o`: it makes a copy with `Workspace::fork`, as in section 3.9, rule 2, calls `set_text` on the copy with that text, and does steps 3 to 5 on the copy. A Canoa member access on a foreign value is not checked by Canoa (`../language/interop.md`, section 6.7), so the probe gives no error of its own in the place of a value. As a statement of its own, `document.x` drops a value (CN2614); when the probe `x` gives an error, the server uses the probe `x()`. A foreign value also fits no typed place before its `as`: in `print(node.)` both probes give an error. Then the member stands alone, as a call: the rest of its statement becomes spaces, so the offsets before `o` stay. (CD-editors-79) The position sent to the engine is the start of the probe word in the generated file. The generated file then holds the probe; it is written again before the next question about `F` (step 2 sees that it was not made from the current text) and by the next stage-B job. (CD-editors-28)

**A question about names.** For the names of section 3.18 no text of `F` can hold the question, so the server writes one of these texts to the path of the generated file of `F`, where a relative specifier has its meaning, and asks at the mark `|`. Another module can import that file, so the server keeps the text that was there and writes it back before a question about another file. The texts, with the mark: `import { | } from "zod";` for the names of a module; `import type * as names from "zod"; export type T = names.|;` for its types; `globalThis.|;` for `ts:global` and for a word in a raw text, because 7.0 gives no global names at a bare word (measured on 7.0.2). Keywords, `default`, and names that are not names of Canoa are left out. The names join those that section 3.18 finds on the disk, which are the answer when the engine cannot answer. (CD-editors-78)

Measured with `tsc` 7.0.2: after `document.x` was written into a generated file and `updateSnapshot` took the change, `getCompletionsAtPosition` at the start of `x` gave 271 entries, among them `createElement`, `body` and `title` (measured for this chapter).

### 4.5 Positions in both directions

**From Canoa to the engine.** For an offset `o` in the Canoa file `F`:

1. Take the `OutputFile` `G` of `F` of section 4.4.
2. Find the output offset `b` of `o` by the reverse lookup of `architecture.md`, section 14.3: the shortest `Source` or `Raw` entry whose source range holds `o` or ends at `o` (`source.start <= o <= source.end`), so the end of a word, where a completion asks, still finds the entry of the word; on a tie, the one that holds `o`, then the last in the order of the map. For a `Raw` entry, and for an entry whose two ranges have the same length, `b = out.start + (o − source.start)`; else `b` counts from the end of the entry or is its start, as `architecture.md`, section 14.3 says. With no such entry, the position has no engine position, and the request gets the answer of Canoa. (CD-editors-53)
3. The engine position is the path of `G` and `to_utf16(G.text, b)` (section 4.3). Positions of the API are UTF-16 code units (`../language/interop.md`, section 6.12, rule 2).

**From the engine to Canoa.** For a UTF-16 span `[u1, u2)` in the file `G`. No answer of 7.0.2 or 7.1.2 holds such a span: their completion entries have no `replacementSpan`, so every item of 0.1 uses the word range of section 3.1.

1. `b1 = from_utf16(G.text, u1)` and `b2 = from_utf16(G.text, u2)`.
2. `E = SpanMap::find(b1)` (`architecture.md`, section 14.3). When `E` is a `Raw` entry, or a `Source` entry whose two ranges have the same length, and `b2 <= E.out.end`, the Canoa range is `[E.source.start + (b1 − E.out.start), E.source.start + (b2 − E.out.start))`. Otherwise the span has no Canoa range, and the item uses the word range of section 3.1 instead. (CD-editors-53)

### 4.6 The requests that go to the engine

An offset `o` of a file `F` is a **foreign place** for a request when one row of this table holds (`../language/interop.md`, section 6.12, rule 3; TOOL8). It is a **foreign position** when, in addition, the engine of the owner of `F` is on and running; only then does the request go to the engine.

| Request | `o` is a foreign place when | Question |
| --- | --- | --- |
| `textDocument/hover` | `o` is in the content of a raw text with the tag `ts`; or the target of `resolve(F, o)` is a foreign value; or the innermost expression whose span holds `o` has the type `{foreign}`; and a word stands at `o` (section 3.1) | `Ask::Hover` at `o` |
| `textDocument/completion` | `o` is in the content of a raw text with the tag `ts`; or the context is a member (section 3.3, row 4) and the receiver has the type `{foreign}` or is a name of `import * as` from a `ts:` module; or section 3.18 asks for names of `ts` | `Ask::Completion` at `o`, with the probe of section 4.4 when the member name is empty, or with a text of its own for names |
| `textDocument/definition` | as for `textDocument/hover` | `Ask::Definition` at `o` |
| `textDocument/signatureHelp` | `o` is in the content of a raw text with the tag `ts`; or the callee of the call of section 3.6, step 1 has the type `{foreign}` | `Ask::Signature` at the last character of the callee |

**A call in raw text.** Canoa does not parse the content of a raw text, so for signature help there the call is found from the characters: walk back from `o` inside the content, counting `)`, `]` and `}` against `(`, `[` and `{`, to the first `(` that is open at `o`. The argument index is the number of `,` at depth 0 between that `(` and `o`, and the argument count is that index plus 1. The callee ends at the last character before the `(` that is not white space. With no such `(` in the content, the answer is `null`. Strings and comments of the content are not skipped. (CD-editors-29)

A raw text with the tag `ts` stands in the body of an inline `extern fn`, in an `extern type`, or at the top level of a module (FFI2, FFI3). Its content is printed byte for byte with a `Raw` entry (`architecture.md`, section 14.1), so every offset of it maps. A raw text inside a branch of `#if` that the configuration of stage B does not take is not in the generated file and does not map (section 4.5, step 2).

For a hover and a definition on an imported name of `ts`, and for a definition on a `ts:` specifier, the question has a text of its own (section 4.4): `import { |make } from "zod";`, `|document;` for `ts:global`, or `import "|zod";`, asked at the mark `|`. (CD-editors-80)

Every other request, and every request at a foreign place that is not a foreign position, is answered by Canoa (section 3). The engine never answers a request on a position that is not foreign. Raw text of the targets `rust`, `swift` and `kotlin` has the completion, the hover and the definition of section 3.18, and no signature help in 0.1 (TOOL8).

### 4.7 The calls and the answers

The frames are JSON-RPC 2.0 with the `Content-Length` header of LSP, on the standard input and output of the child. Each call names the snapshot `S` and the project `P` that the last `updateSnapshot` or `createSnapshot` gave.

| Step | Wire 7.0 (run on `tsc` 7.0.2) | Wire 7.1 (run on `tsc` 7.1.2) |
| --- | --- | --- |
| start | `initialize {}` gives `{ useCaseSensitiveFileNames, currentDirectory }` | `initialize {}` gives `{ caseSensitivity, currentDirectory }` |
| open | `updateSnapshot { openProjects: [<tsconfig path>] }` gives `{ snapshot, projects }`; `P` is `projects[0].id`, the path of the `tsconfig.json` | `createSnapshot { openProjects: [<tsconfig path>] }` gives `{ snapshot, projects }`; `P` is `projects[0].handle`, a number |
| a file was written | `updateSnapshot { fileChanges: { changed: [<paths>] } }`, then `release { snapshot: <old S> }` | `updateSnapshot { snapshot: S, changes: { openProjects: [<tsconfig path>], fileSystem: { kind: "layer", files: { <path>: <text> } } } }`, then `release { snapshot: <old S> }` |

The questions use the same methods and fields on both wires; only the type of `P` differs:

1. **Hover.** `getSymbolAtPosition { snapshot, project, file, position }`. When the symbol has the flag `Alias`, `getAliasedSymbol { snapshot, project, symbol }`, because the documentation of an alias is empty. Then `getTypeAtPosition { snapshot, project, file, position }` and `typeToString { snapshot, project, type, flags: 1 }` (1 is `NoTruncation`), and `getDocumentationComment { snapshot, project, symbol }`. The hover of the editor is a fence tagged `ts` that holds `<name>: <type text>` (the type text alone when there is no symbol), then the documentation. Its range is the word range at `o` (section 3.1). The answer is `Answer::Nothing` when the symbol is the module of the file (its name starts with `"`), as in a comment, and when the type is the error type (`intrinsicName` is `error`, printed as `any`), as on a keyword or on a name that TypeScript does not know.
2. **Completion.** `getCompletionsAtPosition { snapshot, project, file, position, triggerCharacter: "." }` (no `triggerCharacter` inside raw text). Each entry gives one completion item: `label` is its `name`, `kind` is its `kind` (a number of the LSP `CompletionItemKind`, measured on 7.0.2), `sortText` is its `sortText`, and the `textEdit` replaces the word range with the name. These items have no `data` and are not resolved: `completionItem/resolve` returns them unchanged.
3. **Signature help.** `getTypeAtPosition` at the last character of the callee, then `typeToString { ..., flags: 1 }`. The text is one signature `(a: A, b?: B) => R`, or several in the form `{ <sig>; <sig>; }`. The labels are the text, or the parts between the outer braces cut at each `;` at bracket depth 0, trimmed; a part that does not start with `(` or `<` is a property, not a signature, and is dropped. When no label is left, the answer is `Answer::Nothing`. The parameters of a label are the parts of its first list in parentheses at depth 0 (after an optional `<...>`), cut at each `,` at depth 0, trimmed; the depth counts `(`, `[`, `{` and `<` against `)`, `]`, `}` and a `>` that does not follow `=`. The active signature is the first one whose parameter count is at least the argument count of section 3.6, step 4 (in raw text, of section 4.6), or the last one when none is; the active parameter is the argument index of the same rule. The parameters become `[start, end]` offsets in the label, as in section 3.6, step 3. The documentation comes from `getSymbolAtPosition` and `getDocumentationComment` at the same position. Wire 7.0 has no `signatureToString` (measured: "unknown API method"), so both wires use `typeToString`. (CD-editors-29)
4. **Definition.** `getSymbolAtPosition`, and `getAliasedSymbol` as for a hover. A symbol has the field `valueDeclaration` or `declarations`, whose handles are texts `<node>.<kind>.<file>`. `getSourceFile { snapshot, project, file }` gives `{ data }`, the encoded tree in base64: the number (32 bits, little-endian) at byte 40 is the start of the nodes, each node has 28 bytes, and its second number is the UTF-16 offset where it starts, before its comments. The location is the name after that offset. A file of the check folder is the copy of a file of the project, and the answer names that one. A generated file is no answer: then Canoa answers alone. An interface and a type alias with no value, and any interface at a place for a type, have the hover `interface <name>` or `type <name>` with the documentation, and the question about such a name of `ts:global` has the text `type T = |EventInit;`. A handle of another form gives `Answer::Nothing`: the form is measured on 7.0.2 only. (CD-editors-80)

A call that the engine answers with an error ends the question with `Answer::Nothing`; the request gets the answer of Canoa, and the server writes a log line. The engine stays on.

### 4.8 When the engine is missing or fails

| Case | What the server does |
| --- | --- |
| the engine is off (section 4.2, rule 3) | one message for the root package; every request gets the answer of Canoa |
| the engine does not start (`HostError`) | a log line and one `window/showMessage` of type Warning: "The TypeScript engine did not start: `<reason>`." The engine of the root package is off until the server restarts. |
| the engine ends (`on_event` gets `None`; `architecture.md`, section 13.2, rule 5) | every waiting question gets the answer of Canoa; one `window/showMessage` of type Warning: "The TypeScript engine stopped. Suggestions on TypeScript values are off until the language server restarts." The server does not start it again in the same session. |
| a frame that is not JSON-RPC, or an answer to an unknown id | the server stops the engine with `Engine::stop(Duration::ZERO)`, so the loop does not wait, and handles it as the row above, one time: a later end event of that child changes nothing |
| a call answered with an error | section 4.7: that question gets the answer of Canoa; the engine stays on |
| no answer within 2 seconds | section 4.3: that question gets the answer of Canoa; the engine stays on |

An engine that is off never stops the other features. (CD-editors-25)

## 5. Tests of the server

The server has two kinds of tests: scenes in memory, which `cargo test` runs on every CI host of TEST6, and sessions over stdio, which run the real binary for the gates of M4 and M7.

### 5.1 Scenes in memory

A scene runs the server through a connection in memory: `lsp_server::Connection::memory()` (TEST2; `architecture.md`, section 13.4). (CD-editors-30)

1. **The entry.** `run_lsp` reads the arguments, makes the stdio connection, and calls `serve(connection, ServeOptions { idle: Idle::Timer })`, which holds the whole loop. A scene calls `serve` on a thread with one end of `Connection::memory()` and `Idle::Manual`, and speaks to it with the other end:

   ```rust
   // crates/canoa_lsp/src/lib.rs (the entry of the loop)
   pub struct ServeOptions { pub idle: Idle }

   /// `Timer`: the waits of sections 2.3 and 4.3 run on the clock. `Manual`: a scene drives them (point 3).
   #[derive(Clone, Copy, PartialEq, Eq, Debug)]
   pub enum Idle { Timer, Manual }

   /// Runs the loop of section 2.3 on the connection until `exit`; returns the exit code of section 2.1, rule 4.
   pub fn serve(connection: lsp_server::Connection, options: ServeOptions) -> i32 { todo!() }
   ```

2. **The files.** A scene writes its project into a new folder under the temporary folder of the system: each `canoa.json` and each source file. The host layer reads the files from there, as in the editor.
3. **Determinism.** Two parts of the loop depend on time: the idle wait of section 2.3, point 2, and the time limit of section 4.3. Under `Idle::Manual` both are off: the loop waits with no limit, and a question to the engine has no time limit. The scene sends the notification `canoa/idle` (a method that the server accepts only under `Idle::Manual`) where the editor would be idle, and the loop then does what point 2 of section 2.3 does after 100 ms. And a scene can give the loop a queue of several messages at once with `canoa/batch` (same option), whose parameter is a list of messages: the loop handles them as one queue of section 2.3, point 3. So rules 1 and 2 of section 2.5 are tested without a race. (CD-editors-30)
4. **The checks.** Each answer and each message of the server is compared, as JSON with sorted keys, with an inline snapshot of `expect-test` (`architecture.md`, section 19, rule 7). Paths in the JSON are written relative to the folder of the scene.

The scenes of 0.1, one test each at least. The scenes of the rows tiers, completion, hover, definition and formatting run once on a `.cn` file and once on a `.canoa` file (`testing.md`, section 3.4, test 6):

| Area | Scenes |
| --- | --- |
| process | initialize and capabilities with and without `utf-8` in `positionEncodings`; `shutdown` then `exit` gives 0; `exit` alone gives 1; a request after `shutdown`; an unknown method; an argument other than `--stdio` |
| sync | open, change, close of a file that exists on disk and of one that does not; a watched-file event for a file that is not open; a change that keeps the text |
| requests in a queue | a request and its cancel in one batch (-32800); a request and a later change of its document in one batch (answered on the text before the change, never -32801); a request after `shutdown` and a later change of its document in one batch (-32600); a request and a change of another document (answered) |
| tiers | a pull gives tier 1 only before `canoa/idle`; after `canoa/idle` and the end of the job, `workspace/diagnostic/refresh`, then a pull gives both tiers; `unchanged` with an equal `previousResultId`; a tier-2 result of an old text is not returned |
| project | an error in `canoa.json` with the file open (pulled) and closed (`showMessage`); a dependency package edited in its own document |
| root packages | the template `workspace` of PRJ3: a file of `shared/` answered from the workspace of `shared`, and its change seen in a file of `web/`; a dependency added to `canoa.json` and then removed (discovery again); a loose file with no owner and one outside the source folder (syntax errors, formatting, one `showMessage`) |
| positions | a text with `é`, an emoji and a CJK character, with UTF-16 and with UTF-8 |
| completion | each row of section 3.3; the expected type in an argument, a field, a `return`, an operand, a condition, a choice, an arm, a lambda and a generic call; the order by the expected type; resolve with the same and with a newer version |
| names of other languages | each row of section 3.18 for each target; small packages of each kind in a folder of the test, with no toolchain: a crate with re-exports and a cycle of them, a Swift package, class files in a `.jar`, an `.aar` and a `ct.sym`, `package.json` with `exports`; damaged archives; a file that changes |
| hover | a local, a parameter, a function of an `impl`, a field, a variant, a module alias, a type parameter; a `public` declaration with the native lines of two targets; the same with an error in another file; a non-`public` `extern fn` |
| definition | a local, an imported name, a module, a field through a shorthand field, a prelude name (`null`) |
| signature help | the active parameter at each comma; a `...` parameter; a call with no `)` |
| names | references in every module, with and without the declaration, from an alias and from a dependency package; the highlights of one file; a rename with `documentChanges` and with `changes`; each kind of refusal; a rename in a package that another open project uses; semantic tokens with UTF-16 and with UTF-8; inlay hints before and after the tier-2 job; a cancelled rename and a rename after an edit in one batch; a loose file (`null`) |
| symbols | every row of section 3.7, items in `#if` |
| formatting | a text that changes, a text that does not, a text with a syntax error (`null`) |
| code actions | the fix of a row of SYN14 (safe, preferred); a fix that is not safe; `source.fixAll.canoa` over three rounds; the filters `["source.fixAll.canoa"]` (the request of `codeActionsOnSave`), `["source"]` and `["quickfix"]` |
| stage B | the first open file and each save put their root packages into the queue; a save during a job runs the job again; a project with no `typescript` package gives `typescript-not-checked` on `canoa.json` |
| errors | a panic in a handler gives -32603 and the next request is answered; the message of -32603 is the message of `architecture.md`, section 16, rule 4; a panic in step 2 gives CN0001 in the pull of the root `canoa.json`, and the message of section 2.6, rule 8 when that file is not open; a panic outside the steps in a tier-2 job gives an empty tier-2 result, and the next idle wait starts no job for the same text; a panic while the server applies `didChange` ends `serve` with exit code 3 |

A scene is a few lines of Rust:

```rust
// crates/canoa_lsp/tests/scenes.rs (one scene)
#[test]
fn completion_offers_variants_after_a_leading_dot() {
    let mut scene = Scene::new(&[
        ("canoa.json", r#"{ "targets": { "ts": { "platform": "node" } } }"#),
        ("src/layout.cn", "export enum Align { Left, Right }\nexport fn f(a: Align): bool { return a == . }\n"),
    ]);
    scene.open("src/layout.cn");
    let answer = scene.request("textDocument/completion", scene.at("src/layout.cn", 1, 43));
    expect![[r#"["Left", "Right"]"#]].assert_eq(&scene.labels(&answer));
}
```

### 5.2 Sessions over stdio

1. **The gate of M4** (ROAD): a script starts the built binary `canoa lsp`, opens a project with a `.cn` file and a `.canoa` file, and gets diagnostics, completion, hover, definition and formatting in each. The time of the gate, from an edit of one function body in a file of 2,000 lines to its diagnostics, is the row "an edit to the diagnostics" of the compiler benchmark of `testing.md`, section 12.6, on the machine of section 12.4 there: 50 ms, the one number of TEST4 (TOOL7). The script does not measure time, because a CI runner is not that machine. (CD-editors-55)
2. **The gate of M7** (ROAD): a script opens the example web project with its `node_modules`, opens a file, so that stage B writes the check folder, and gets a completion after `document.` and a hover on a member of an npm type, at Canoa positions. It runs two times: with the oldest supported `typescript` from 7.0 and with the newest (TOOL9). It is not a gate of 0.1 (section 4.1).
3. Both scripts are Rust tests in `crates/canoa_lsp/tests/stdio.rs` that start the binary with `canoa_host`; CI runs them on Linux x64 (TEST6).

## 6. The VS Code extension

The extension is a thin client: the TextMate grammar `source.canoa`, snippets, the JSON schema of `canoa.json`, and a client that starts `canoa lsp` (TOOL8). It comes at M4 (TOOL8, ROAD).

### 6.1 The files

| File | Content |
| --- | --- |
| `editors/vscode/package.json` | the manifest of section 6.2 |
| `editors/vscode/package-lock.json` | the exact versions of the npm packages |
| `editors/vscode/tsconfig.json` | the TypeScript settings of `src/` (`strict`, `module` and `moduleResolution` `node16`, `noEmit`), which `npm run typecheck` checks, because esbuild does not check types |
| `editors/vscode/esbuild.mjs` | the bundle step: `src/extension.ts` into `dist/extension.js`, with `bundle: true`, `platform: "node"`, `format: "cjs"`, `external: ["vscode"]` |
| `editors/vscode/src/extension.ts` | `activate` and `deactivate`: the client (section 6.3) |
| `editors/vscode/src/binary.ts` | `findCanoa`: the lookup of PRJ5 (section 6.3) |
| `editors/vscode/language-configuration.json` | comments, brackets, pairs, indentation (section 6.6) |
| `editors/vscode/syntaxes/canoa.tmLanguage.json` | the TextMate grammar (section 6.5); its keyword and operator lists are generated (section 9) |
| `editors/vscode/snippets/canoa.json` | the snippets (section 6.7) |
| `editors/vscode/schemas/canoa.schema.json` | the JSON schema of `canoa.json` (section 6.8) |
| `editors/vscode/features.cjs`, `project.cjs` | the commands, the tasks and the Test Explorer (section 6.11) |
| `editors/vscode/test/grammar.test.mjs` and `editors/vscode/test/fixtures/` | the grammar tests (section 6.9) |
| `editors/vscode/test/extension/` and `editors/vscode/.vscode-test.mjs` | the extension tests (section 6.9) |
| `editors/vscode/images/icon.png` | the icon of the extension, a PNG of 256 by 256 pixels (`vsce` refuses SVG), made from `../brand/canoa-app-icon.svg` |
| `editors/vscode/images/file-light.svg`, `file-dark.svg` | the icon of a Canoa file in a light and in a dark theme (`../brand.md`, section 3) |
| `editors/vscode/README.md`, `CHANGELOG.md`, `LICENSE` | the page of the Marketplace, the changes, the license of the repository |
| `editors/vscode/.vscodeignore` | everything except `dist/`, `syntaxes/`, `snippets/`, `schemas/`, `images/`, `language-configuration.json`, `package.json`, `README.md`, `CHANGELOG.md` and `LICENSE` |

`dist/` and `node_modules/` are not committed.

### 6.2 The manifest `package.json`

```json
{
  "name": "canoa",
  "displayName": "Canoa",
  "description": "Canoa: diagnostics, completion, hover, formatting and colors for .cn and .canoa files.",
  "publisher": "canoalang",
  "version": "0.1.0",
  "license": "MIT OR Apache-2.0",
  "private": true,
  "repository": { "type": "git", "url": "https://github.com/canoalang/canoa", "directory": "editors/vscode" },
  "engines": { "vscode": "^1.91.0" },
  "categories": ["Programming Languages", "Formatters", "Snippets"],
  "icon": "images/icon.png",
  "main": "./dist/extension.js",
  "activationEvents": [],
  "capabilities": {
    "untrustedWorkspaces": {
      "supported": "limited",
      "description": "The language server runs the project's own canoa and tsc, so it starts only in a trusted workspace. Colors and snippets work in every workspace."
    },
    "virtualWorkspaces": { "supported": false, "description": "The Canoa language server reads files on disk." }
  },
  "contributes": {
    "languages": [
      {
        "id": "canoa",
        "aliases": ["Canoa", "canoa"],
        "extensions": [".cn", ".canoa"],
        "configuration": "./language-configuration.json",
        "icon": { "light": "./images/file-light.svg", "dark": "./images/file-dark.svg" }
      },
      { "id": "jsonc", "filenames": ["canoa.json"] }
    ],
    "grammars": [
      {
        "language": "canoa",
        "scopeName": "source.canoa",
        "path": "./syntaxes/canoa.tmLanguage.json",
        "embeddedLanguages": {
          "meta.embedded.block.typescript": "typescript",
          "meta.embedded.line.typescript": "typescript",
          "meta.embedded.block.rust": "rust",
          "meta.embedded.line.rust": "rust",
          "meta.embedded.block.swift": "swift",
          "meta.embedded.line.swift": "swift",
          "meta.embedded.block.kotlin": "kotlin",
          "meta.embedded.line.kotlin": "kotlin"
        }
      }
    ],
    "snippets": [{ "language": "canoa", "path": "./snippets/canoa.json" }],
    "jsonValidation": [{ "fileMatch": "canoa.json", "url": "./schemas/canoa.schema.json" }],
    "configurationDefaults": {
      "[canoa]": {
        "editor.tabSize": 2,
        "editor.insertSpaces": true,
        "editor.quickSuggestions": { "other": "on", "comments": "off", "strings": "on" },
        "editor.codeActionsOnSave": { "source.fixAll.canoa": "explicit" }
      }
    },
    "commands": [{ "command": "canoa.restartServer", "title": "Restart Language Server", "category": "Canoa" }]
  },
  "scripts": {
    "build": "node esbuild.mjs",
    "typecheck": "tsc -p tsconfig.json",
    "test": "node --test test/grammar.test.mjs",
    "test:extension": "vscode-test",
    "package": "vsce package --no-dependencies --out dist/canoa.vsix"
  },
  "dependencies": { "vscode-languageclient": "12.0.0" },
  "devDependencies": {
    "@types/vscode": "1.91.0",
    "@vscode/test-cli": "0.0.15",
    "@vscode/test-electron": "3.1.0",
    "@vscode/vsce": "4.1.1",
    "esbuild": "0.28.2",
    "ovsx": "1.4.0",
    "typescript": "7.0.2",
    "vscode-oniguruma": "2.0.1",
    "vscode-textmate": "9.4.0"
  }
}
```

Rules (evidence `canoa-specs/survey/research-editors.md`, sections 2 and 3):

1. **One language id.** `.cn` and `.canoa` both map to the language id `canoa` (ID2, ID3, TOOL8). The alias `Canoa` is the name in the language picker.
2. **`canoa.json` is JSON with comments** (PRJ1): the second entry of `languages` gives it the language `jsonc`, and `jsonValidation` gives it the schema. The client also syncs it (section 6.3), so the client pulls its diagnostics from the server (section 2.6, rule 8).
3. **Activation.** `activationEvents` is empty: VS Code activates an extension for the languages it contributes. The extension does not activate on a folder that holds only `canoa.json`.
4. **The floor** `^1.91.0` is the floor of `vscode-languageclient` 12.0.0, and `@types/vscode` is pinned to it, because `vsce` refuses a newer one.
5. **No setting for the binary.** The extension has no setting `canoa.server.path`: the binary comes from the rule of PRJ5 only (TOOL8), and `CANOA_BINARY` serves the case of a binary outside the project. (CD-editors-31)
6. **Suggestions in strings.** `editor.quickSuggestions` is on in strings, because a module specifier is one; in every other string the server has nothing to offer.
7. **No format on save by default.** The format is canonical, but a save that reformats code that a person did not touch is a choice of the person. `editor.formatOnSave` stays at its default. `source.fixAll.canoa` on an explicit save is the default (`../language/typescript-forms.md`, CD-tsforms-9). (CD-editors-32)
7. **Semantic tokens and inlay hints need no entry.** The legend of section 3.11 holds standard names only, which VS Code maps to TextMate scopes itself, so there is no `semanticTokenScopes`. The client library asks for both, and the settings `editor.semanticHighlighting.enabled` and `editor.inlayHints.enabled` turn them off.

### 6.3 The client and the binary

`src/extension.ts`:

1. **`activate(context)`** makes the output channel "Canoa" (its log takes the standard error of the server), registers the command `canoa.restartServer`, and subscribes to `vscode.workspace.onDidGrantWorkspaceTrust`. Then it calls `start()`.
2. **`start()`**: when `vscode.workspace.isTrusted` is false, it does nothing: in Restricted Mode no server starts, because the server runs the project's binary and the project's `tsc` (section 2.6, rule 6; section 4). On a grant of trust it calls `start()` again. (CD-editors-33) When trusted, it calls `findCanoa()`, which gives the path of the binary or an error message. With an error message it shows that message as an error, with the button "Retry", which calls `start()`. With a binary it makes the client:
   - `ServerOptions`: `{ command: <path>, args: ["lsp"] }`, with no `transport`, so the client speaks on stdio and adds no argument;
   - `LanguageClientOptions`: `documentSelector` `[{ scheme: "file", language: "canoa" }, { scheme: "untitled", language: "canoa" }, { scheme: "file", pattern: "**/canoa.json" }]`, `outputChannel` the channel of point 1, and `diagnosticPullOptions` `{ onChange: true, onSave: true }`;
   - the client id `canoa` and the name "Canoa", so the setting `canoa.trace.server` of `vscode-languageclient` works without a declaration.
3. **`canoa.restartServer`** stops the client when it runs, then calls `start()`, so a new `npm install` is seen. A change of the setting `canoa.server.path` does the same.
4. **`deactivate()`** stops the client and returns its promise.

`src/binary.ts`, `findCanoa()`, is the rule of PRJ5, which editors use too (PRJ5, TOOL8), as `cli-and-projects.md`, section 9 writes it out. It runs in the extension host, which has Node and `fs`:

1. The environment variable `CANOA_BINARY` of the extension host, when it is not empty. The path is used as it is; a path that does not exist gives the message "CANOA_BINARY names `<path>`, which does not exist."
2. **The manifest folder** `M`: the folder of the `canoa.json` that owns the **activating document** (section 2.2, rule 1): the first entry of `vscode.workspace.textDocuments` whose `languageId` is `canoa` and whose URI has the scheme `file`, at the time of `start()`. When there is no such document, or it has no owner, `M` is the first workspace folder. From `M` upwards, the first folder that holds `node_modules/canoa`. Take its real path `r` (`fs.realpathSync`), and then the file `<dirname(r)>/@canoa/cli-<platform>-<arch>/canoa`, with `canoa.exe` on Windows, where `<platform>` is `process.platform` (`darwin`, `linux`, `win32`) and `<arch>` is `process.arch` (`x64`, `arm64`). With npm the real path is the folder itself; with pnpm it is the folder inside `node_modules/.pnpm/`, with the isolated linker of Bun the folder inside `node_modules/.bun/`, and with Deno the folder inside `node_modules/.deno/`; there the platform package is its sibling. When the file exists, it is the binary. When `node_modules/canoa` exists and the file does not, the lookup stops with the message of `cli-and-projects.md`, section 9: "`r` has no package @canoa/cli-<platform>-<arch>. Run `npm install`." It does not go on to point 3. (CD-editors-34) When the glibc fallback of `npm-and-vite.md`, section 4.3 applies, the lookup takes the folder `@canoa/cli-<platform>-<arch>-musl` when the first folder has no file, and it stops only when neither has it (PRJ5; CD-npm-12).
3. `canoa` on `PATH`: the first folder of `PATH`, in order, that holds a file `canoa` (on Windows `canoa.exe`, else `canoa.cmd`). The file can be the launcher of the npm package, so the extension runs it one time with the argument `--exe-path` (through the shell for a `.cmd` file) and takes the first line of its output as the binary (`cli-and-projects.md`, sections 4.15 and 9; `npm-and-vite.md`, section 3.5). When that run fails, nothing is found.
4. Nothing found: the message of PRJ5, "Run `npm install`, or put canoa on PATH, or set CANOA_BINARY."

The scope `@canoa` is one constant of `src/binary.ts`: the test of the release job checks that it equals the scope of `npm-and-vite.md`, section 3.1, which becomes `@canoalang` when `@canoa` is not free (`npm-and-vite.md`, section 4.4, step 2). The extension never runs `node_modules/.bin/canoa`, which is a shell script under pnpm and a `.cmd` file on Windows, and starts Node only through the launcher on `PATH`, one time, in point 3 (PRJ5, TOOL8).

The extension holds no binary of its own: the binary is the version that the project pins, so the editor and `canoa check` give the same diagnostics. The package is one VSIX for all platforms (section 6.10). (CD-editors-35)

One server serves the whole editor folder (section 2.2), and it starts one binary. When two root packages of the folder pin two versions, the version of the owner of the activating document serves both.

### 6.4 Trust

`capabilities.untrustedWorkspaces.supported` is `"limited"`. In Restricted Mode the declarative parts work (the grammar, the snippets, the language configuration, the schema), and no server starts (section 6.3, point 2). Both modes are tested (section 6.9).

### 6.5 The TextMate grammar

`syntaxes/canoa.tmLanguage.json` has the `scopeName` `source.canoa`. It is lexical: it colors tokens and never resolves a name (`../language/grammar.md`, section 8.4; evidence `canoa-specs/survey/research-editors.md`, section 3.6). Its scopes are the scopes of the table of `../language/grammar.md`, section 8.4, with the suffix `.canoa`.

**The top-level patterns**, in this order: `#comments`, `#raw`, `#attribute`, `#strings`, `#template`, `#numbers`, `#member`, `#function-name`, `#keywords`, `#type-name`, `#operators`, `#punctuation`. TextMate takes the match that starts first on the line, and of two matches that start at the same place, the one of the earlier pattern. A member name and the name of a function take any Word, keywords included (`../language/grammar.md`, section 3.4, rule 5), so their entries come before `#keywords`: in `x.match(y)` and in `fn new()` inside an `impl`, the Word is a name. `#type-name` comes after `#keywords`, so that in `for (const type of types)` the word `of` stays a keyword. The repository holds one entry for each:

| Entry | Rule |
| --- | --- |
| `comments` | `/**` (not followed by `/`) to `*/` as `comment.block.documentation.canoa`; `/*` to `*/` as `comment.block.canoa`; `//` to the line end as `comment.line.double-slash.canoa` |
| `raw` | the twelve rules of the raw text below |
| `attribute` | `@` followed at once by a tag and `(`, to the matching `)`, as `meta.decorator.canoa`; a nested rule counts the parentheses (`../language/grammar.md`, section 3.9); a mark `@` followed by a Word, as `meta.decorator.canoa` |
| `strings` | `"` to `"` as `string.quoted.double.canoa` and `'` to `'` as `string.quoted.single.canoa`, each with the escapes of `../language/grammar.md`, section 3.6 as `constant.character.escape.canoa` |
| `template` | `` ` `` to `` ` `` as `string.template.canoa`, with escapes, and holes `${` to `}` with the scopes of the hole punctuation; inside a hole the top-level patterns, with a nested rule for `{` and `}` so that the hole ends at its own `}` |
| `numbers` | the literals of `../language/grammar.md`, section 3.5, as `constant.numeric.canoa` |
| `member` | `(?<=[^.]\.\|^\.)[A-Za-z_][A-Za-z0-9_]*` as `variable.other.property.canoa`: a Word after `.` or `?.`, and not after the `..` of a range or the `...` of a spread |
| `function-name` | `(?<=\bfn )[A-Za-z_][A-Za-z0-9_]*` as `entity.name.function.canoa` |
| `keywords` | **generated** (section 9): first the patterns of the contextual keywords below, in the order of their table; then one `match` for each scope of the table of `../language/grammar.md`, section 8.4, in the order of its rows, with the reserved words of that scope, sorted by code point, as `\b(?:w1\|w2\|...)\b`. The pattern of `keyword.control.canoa` ends with `\|#(?:else\|if)\b`, for `#if` and `#else` |
| `type-name` | `(?<=\btype \|\benum \|\bimpl )[A-Za-z_][A-Za-z0-9_]*` as `entity.name.type.canoa`; it also takes the name after `extern type` |
| `operators` | **generated** (section 9): the Canoa operators (section 9.2, rule 2) as `keyword.operator.canoa`, longest first |
| `punctuation` | `,` `;` `:` and the brackets |

**Contextual keywords** (`../language/grammar.md`, section 3.4, rule 2). A contextual word gets a keyword scope only in the place where it is a keyword; everywhere else it is a plain identifier: in `const type = event.type` neither `type` is a keyword, and in `for (const of of ofs)` only the second `of` is. Each pattern is a `match` whose group 1, the word, takes the scope (`captures`), so the blanks before the word take none. Each lookbehind is a choice of parts of fixed width, which Oniguruma accepts. The generated patterns are (CD-editors-36):

| Word | Pattern | Scope |
| --- | --- | --- |
| `from` | `\b(from)\b(?=[ \t]*")` | `keyword.control.import.canoa` |
| `of` | `(?<=[\w)\]}] )(?<!\bconst \|\blet )(of)\b(?= )` | `keyword.operator.expression.canoa` |
| `type` | three patterns: `(?:^[ \t]*\|(?<=\bexport \|\bpublic \|\bextern ))(type)\b(?=[ \t]+[A-Za-z_])`; `(?<=\bimport )(type)\b(?=[ \t]*[{*])`; `(?<=\bexport )(type)\b(?=[ \t]*\{)` | `storage.type.canoa` |
| `test` | `^[ \t]*(test)\b(?=[ \t]*")` | `storage.type.canoa` |
| `ts`, `rust`, `swift`, `kotlin` | only inside the rules `raw` and `attribute` | `entity.name.function.tagged-template.canoa` in `raw` |

A lexical grammar does not see every place of `../language/grammar.md`, section 3.4, rule 2: `type` after an attribute or a mark on the same line gets no scope, and the name after it still gets `entity.name.type.canoa`. The words for later and the TypeScript words have no keyword scope; the diagnostics mark them (`../language/grammar.md`, section 8.4).

**Raw text** (TOOL8; `../language/grammar.md`, section 3.8). For each tag `t` with its language `L` and grammar `G` (`ts`: `typescript`, `source.ts`; `rust`: `rust`, `source.rust`; `swift`: `swift`, `source.swift`; `kotlin`: `kotlin`, `source.kotlin`), the entry `raw` holds three rules, in this order. `n` is the length of the opening fence, captured as group 2 and matched again by a back-reference. (CD-editors-37)

1. **The block**, the canonical shape with a line end: `begin` is `` \b(t)(`+)[ \t]*$ ``, the tag and an opening fence that ends its line. `end` is `` ^[ \t]*(\2)(?!`) ``, a closing fence of exactly `n` backticks first on its line. The tag is `entity.name.function.tagged-template.canoa`, the fences `punctuation.definition.raw.begin.canoa` and `punctuation.definition.raw.end.canoa`. Inside, one rule with `begin` `(^|\G)(\s*)(.*)`, `while` `` (^|\G)(?![ \t]*`) ``, `contentName` `meta.embedded.block.L`, and the patterns `include: G`. The `while` is tested at the start of each line before `G` sees the line, so the embedded grammar can never run past the closing fence, whatever it leaves open (a quote, a `/*`, a `<`), also when text follows the fence on its line (`` ``` } ``).
2. **The line**: `match` `` \b(t)(`+)(.*?)(?<!`)(\2)(?!`) `` on one line, with group 3 named `meta.embedded.line.L` and the patterns `include: G` inside that capture.
3. **Any other shape**: `begin` `` \b(t)(`+) ``, `end` `` (?<!`)(\2)(?!`) ``, `contentName` `string.template.canoa`, no patterns: the end is the fence of FFI3, a run of exactly `n` backticks (TOOL8).

In rule 1, the `while` cannot know `n`: a `while` sees only the captures of its own `begin`. So every line whose first character after blanks is a backtick ends the embedded rule: the line of the closing fence, which the `end` then matches, and a line of the content that starts with a backtick, which the `end` does not match. After such a content line, the inner rule starts again on the next line. So a content line that starts with a backtick has no color of `G`, and every other line keeps it. VS Code has no Kotlin grammar of its own; with no extension that gives `source.kotlin`, the content of a `kotlin` raw text has only its `meta.embedded` scope. The content scope names use the language ids of VS Code (`meta.embedded.block.typescript`), which `embeddedLanguages` maps (section 6.2). (CD-editors-37)

````canoa
ts```
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}
```

extern fn opacity(level: float): float { ts`clamp01(level)` }

extern fn label(n: int): string { ts`` `n=${n}` `` }
````

In this file `raw.cn`, the first raw text has the canonical shape and gets `meta.embedded.block.typescript` (rule 1); `` ts`clamp01(level)` `` stands on one line and gets `meta.embedded.line.typescript` (rule 2); `` ts`` `n=${n}` `` `` has a fence of two backticks, and its content, a TypeScript template, is colored by rule 2, because the single backticks inside are not its fence.

### 6.6 The language configuration

`language-configuration.json`:

```json
{
  "comments": { "lineComment": "//", "blockComment": ["/*", "*/"] },
  "brackets": [["{", "}"], ["[", "]"], ["(", ")"]],
  "autoClosingPairs": [
    { "open": "{", "close": "}" },
    { "open": "[", "close": "]" },
    { "open": "(", "close": ")" },
    { "open": "\"", "close": "\"", "notIn": ["string", "comment"] },
    { "open": "'", "close": "'", "notIn": ["string", "comment"] },
    { "open": "`", "close": "`", "notIn": ["string", "comment"] },
    { "open": "/**", "close": " */", "notIn": ["string"] }
  ],
  "surroundingPairs": [["{", "}"], ["[", "]"], ["(", ")"], ["\"", "\""], ["'", "'"], ["`", "`"]],
  "indentationRules": {
    "increaseIndentPattern": "^.*(\\{[^}]*|\\([^)]*|\\[[^\\]]*)$",
    "decreaseIndentPattern": "^\\s*[\\}\\]\\)]"
  },
  "onEnterRules": [
    { "beforeText": "^\\s*/\\*\\*(?!/)([^\\*]|\\*(?!/))*$", "afterText": "^\\s*\\*/$", "action": { "indent": "indentOutdent", "appendText": " * " } },
    { "beforeText": "^\\s*/\\*\\*(?!/)([^\\*]|\\*(?!/))*$", "action": { "indent": "none", "appendText": " * " } },
    { "beforeText": "^(\\t|[ ])*[ ]\\*([ ]([^\\*]|\\*(?!/))*)?$", "action": { "indent": "none", "appendText": "* " } },
    { "beforeText": "^(\\t|[ ])*[ ]\\*/\\s*$", "action": { "indent": "none", "removeText": 1 } }
  ]
}
```

The indentation is the format of `../language/grammar.md`, section 10.1: two spaces, no tab (section 6.2, `configurationDefaults`). `'` pairs because Canoa has `char` literals. The rules of `onEnterRules` continue a doc comment (`../language/grammar.md`, section 2.4).

### 6.7 Snippets

`snippets/canoa.json` holds these snippets, each for the language `canoa`. Each body, with its placeholders filled, is valid Canoa in the canonical format (CD-editors-38):

| Prefix | Description | Body |
| --- | --- | --- |
| `fn` | function | `fn ${1:name}(${2}): ${3:int} {` / `  $0` / `}` |
| `efn` | exported function | `export fn ${1:name}(${2}): ${3:int} {` / `  $0` / `}` |
| `type` | record type | `type ${1:Name} = { ${2:field}: ${3:int} }` |
| `enum` | enum | `enum ${1:Name} { ${2:First}, ${3:Second} }` |
| `impl` | impl block | `impl ${1:Name} {` / `  fn ${2:name}(self): ${3:int} {` / `    $0` / `  }` / `}` |
| `test` | test | `test "${1:name}" {` / `  $0` / `}` |
| `main` | where the program starts | `export fn main() {` / `  $0` / `}` |
| `if` | condition | `if (${1:condition}) {` / `  $0` / `}` |
| `match` | match | `match (${1:value}) {` / `  ${2:.First} => ${3:0},` / `  $0` / `}` |
| `for` | loop over a list | `for (const ${1:item} of ${2:items}) {` / `  $0` / `}` |
| `import` | named import | `import { $2 } from "${1:./module}"` |
| `extern` | extern function with TypeScript text | `` extern fn ${1:name}(${2}): ${3:int} { ts`${4:0}` } `` |
| `#if` | target condition | `#if (${1:browser}) {` / `  $0` / `}` |

`/` marks a line end of the body. The snippet file is JSON in the format of VS Code: a key for each snippet with `prefix`, `body` (a list of lines) and `description`.

### 6.8 The JSON schema of `canoa.json`

`schemas/canoa.schema.json` is the JSON Schema of `cli-and-projects.md`, section 5.5, copied as it stands there: JSON Schema draft 2020-12, the keys of PRJ1 and no other, because an unknown key is an error (PRJ1; `../language/diagnostics.md`, section 7.12). That section is the one source of the schema; this file is its copy for the editor. In short: the root needs `targets` with at least one of `ts`, `rust`, `swift` and `kotlin`; `targets.ts` needs `platform`, `targets.swift` needs `module`, `targets.kotlin` needs `package` and `platform`; names, paths, modules and packages have patterns; and every object has `additionalProperties: false`.

Its `$id` is the one of `cli-and-projects.md`, section 5.5, `https://canoalang.org/schema/0.1/canoa.json` (ID1). VS Code does not fetch the `$id`: `jsonValidation` names the local file (section 6.2).

A test of `canoa_project` reads `editors/vscode/schemas/canoa.schema.json` and checks that each object has exactly the keys, the required keys and the closed lists that the reader of `canoa.json` accepts, so the copy and the reader cannot drift. When `cli-and-projects.md` changes the schema, the copy changes in the same commit. (CD-editors-39)

### 6.9 Tests of the extension

1. **The grammar** (`npm test`): `test/grammar.test.mjs` loads `syntaxes/canoa.tmLanguage.json` with `vscode-textmate` 9.4.0 and `vscode-oniguruma` 2.0.1, under `node --test`, and tokenizes each file of `test/fixtures/`. Each fixture `x.cn` has a file `x.scopes` with the expected scopes of each token; `UPDATE_SCOPES=1` writes them. The fixtures cover: each generated keyword and operator; each contextual word in its place and as an identifier; templates with nested holes and nested templates; attribute text with nested parentheses; and for each of the four tags, raw text in the three shapes of section 6.5, a block that leaves a quote, a `/*`, a `<` and a `{` open, a fence of three backticks around a content with single backticks, a closing fence followed by ` }` on its line, a content line that starts with a backtick, and a Canoa line after each block that keeps the scopes of Canoa; a keyword after `.` (`x.match`), `fn new` inside an `impl`, `for (const type of types)`, a spread `[...xs]`, a range `0..n`, and `#if` and `#else`. The embedded grammars are not loaded in this test; the test checks the `meta.embedded` scopes and the scopes of Canoa around them.
2. **The extension** (`npm run test:extension`): `@vscode/test-cli` 0.0.15 with `@vscode/test-electron` 3.1.0. Tests: activation on a `.cn` file and on a `.canoa` file; the lookup of section 6.3 with `CANOA_BINARY`, with an npm layout, a pnpm layout, a layout of the isolated linker of Bun and a Deno layout of `node_modules` (a fixture binary that answers `initialize`), with `node_modules/canoa` and no platform package (the message of point 2), with `PATH` (a fixture launcher that answers `--exe-path`), and with nothing (the message of point 4); one pull of diagnostics through the real server; the schema: a `canoa.json` with an unknown key gets a warning, and completion in `targets.ts.platform` offers the four values; Restricted Mode starts no server, and a grant of trust starts it. On Linux the job runs under `xvfb`.
3. CI runs `npm run typecheck`, `npm test` and `npm run test:extension` on the three hosts of TEST6.

### 6.10 Packages and release

1. **Build.** `npm ci`, `npm run build`, `npm run package`: `vsce package --no-dependencies` makes `dist/canoa.vsix` from the bundle. `--no-dependencies` is right because esbuild bundled `vscode-languageclient` into `dist/extension.js`.
2. **One VSIX for all platforms.** The package is built with no `--target`: it holds no binary (section 6.3).
3. **The version.** The extension has the version of the release of `canoa` that it comes with, `major.minor.patch`. The Marketplace takes no pre-release tag in a version, so a pre-release of `canoa` makes no release of the extension. (CD-editors-40)
4. **Publishing** runs in the release workflow of GitHub Actions, with `permissions: { contents: read, id-token: write }`, from M4 on: `npx @vscode/vsce publish --oidc --skip-duplicate --packagePath dist/canoa.vsix` to the Visual Studio Marketplace, and `npx ovsx publish --trusted-publishing --skip-duplicate --packagePath dist/canoa.vsix` to Open VSX, under the publisher and namespace `canoalang`. Both use trusted publishing; no token is stored.

### 6.11 Commands, tasks and tests

`features.cjs` adds what the protocol has no request for. Everything runs the binary of section 6.3, and only in a trusted workspace. (CD-editors-73)

1. **The project** of a command is the folder of the `canoa.json` that owns the active file, else the only one of the workspace, else the one that the person picks.
2. **Commands**: `canoa.run`, `canoa.test`, `canoa.check` and `canoa.build` save all files and run the command as a task in the terminal. `canoa.showOutput` shows the output channel. A file with an `export fn main` has the code lens "Run" above it and the button in the title of the editor. The setting `canoa.target` names the target of `run` and `test`; the default is the first target of `canoa.json`.
3. **Tasks** of the type `canoa` for `check`, `build`, `test`, `run`, `watch` and `fmt` of each project. The problem matcher `$canoa` reads the human form of the diagnostics. The tasks of the extension do not use it, because the server already reports them; it is for the tasks of a person. The paths of `canoa` start at the folder of `canoa.json`, so a task for a project in a subfolder gives its own `fileLocation`.
4. **The Test Explorer** holds a file for each module with tests and an item for each test, from `workspace/symbol` (section 3.16). A run calls `canoa test --message-format json` one time for each project, for one target ("Run") or for all ("Run on every target"), and gives each item its result, its output and the line of its failure. A run of some tests saves the files, reads the lines of the tests again, and passes `<file>:<line>` for each test, or `<file>` when it has all tests of a file (`cli-and-projects.md`, section 4.8). A test that an edit removed, or that the target does not have, is skipped. With an error in the project no test runs, and each wanted item has the error as its message.
5. **The status item** of a Canoa file shows the version of the server, or why it stopped, with "Restart".
6. **Activation** also comes from a `canoa.json` in the workspace (`workspaceContains`), so that the tests and the diagnostics of the project are there before a Canoa file opens. This changes section 6.2, rule 3.

## 7. The Zed extension

The Zed extension comes at M6, after the syntax is frozen (TOOL8, ROAD). It is Rust compiled to WebAssembly, with its own Cargo workspace (TOOL8). Zed builds it with `cargo build --target wasm32-wasip2` inside its folder.

### 7.1 The files

| File | Content |
| --- | --- |
| `editors/zed/extension.toml` | the manifest (section 7.2) |
| `editors/zed/Cargo.toml` | the crate `zed_canoa`, with an empty `[workspace]` table, so that Cargo does not join it to the workspace of the compiler |
| `editors/zed/Cargo.lock` | the exact versions |
| `editors/zed/src/lib.rs` | the code of section 7.3 |
| `editors/zed/languages/canoa/config.toml` | the language (section 7.4) |
| `editors/zed/languages/canoa/highlights.scm` | colors; its keyword and operator lists are generated (section 9) |
| `editors/zed/languages/canoa/brackets.scm` | bracket pairs |
| `editors/zed/languages/canoa/indents.scm` | indentation |
| `editors/zed/languages/canoa/outline.scm` | the outline |
| `editors/zed/languages/canoa/injections.scm` | the languages of raw text and attribute text |
| `editors/zed/languages/canoa/overrides.scm` | the scopes `string` and `comment` that `not_in` of the brackets names (section 7.4) |
| `editors/zed/languages/canoa/textobjects.scm` | the text objects of Vim mode |
| `editors/zed/languages/canoa/runnables.scm` | the run buttons |
| `editors/zed/languages/canoa/tasks.json` | the tasks, with the tags of `runnables.scm` |
| `editors/zed/snippets/canoa.json` | the snippets of section 6.7 |
| `editors/zed/icon_themes/canoa.json`, `editors/zed/icons/` | the icon themes `Canoa Light` and `Canoa Dark`: the icon of a Canoa file, and the icons of Zed for all other files. The user chooses them, because Zed has no icon for a language |
| `editors/zed/LICENSE` | the license of the repository; Zed requires it in the folder of the extension |
| `editors/zed/README.md` | what the extension does and how it finds the binary |

`target/`, and the `grammars/` and `extension.wasm` that an install of the dev extension writes, are not committed (evidence `canoa-specs/survey/research-editors.md`, section 4.8).

### 7.2 The manifest `extension.toml`

```toml
id = "canoa"
name = "Canoa"
version = "0.1.0"
schema_version = 1
authors = ["The Canoa authors"]
description = "Canoa: diagnostics, completion, hover and colors for .cn and .canoa files."
repository = "https://github.com/canoalang/canoa"

[language_servers.canoa]
name = "Canoa"
languages = ["Canoa"]
language_ids = { "Canoa" = "canoa" }

[grammars.canoa]
repository = "https://github.com/canoalang/canoa"
rev = "0000000000000000000000000000000000000000"
path = "grammars/tree-sitter-canoa"

[[capabilities]]
kind = "process:exec"
command = "*"
args = ["--exe-path"]
```

Rules (evidence `canoa-specs/survey/research-editors.md`, section 4):

1. **`rev`** is the full hash of a commit of `canoalang/canoa` on its main branch whose folder `grammars/tree-sitter-canoa` holds the generated parser (section 8.5). The zeros above stand for that hash. A change of the grammar takes two commits: the first changes the grammar and its generated files; the second sets `rev` to the hash of the first. A `file://` URL is never committed (evidence `canoa-specs/survey/poc-impl-editors.md`, the defects of the POC).
2. **The version** of the extension is the version of the release of `canoa` that it comes with, as in VS Code (section 6.10, rule 3).
3. **One capability.** The extension declares `process:exec` for any command with the one argument `--exe-path`: it runs the `canoa` that it found on `PATH` one time, to learn the real binary (`cli-and-projects.md`, section 9; section 7.3, point 3). It downloads no file. A user can withdraw the capability with the setting `granted_extension_capabilities`; then the run fails, and the extension returns the file on `PATH` as it is. Zed starts the command that the extension returns. (CD-editors-41)
4. **The language id.** `language_ids` gives the documents of `Canoa` the language id `canoa`, as in VS Code (ID2; evidence `canoa-specs/survey/research-editors.md`, section 4.1); the server does not read it (section 2.4, rule 3).

`Cargo.toml`:

```toml
[workspace]

[package]
name = "zed_canoa"
version = "0.1.0"
edition = "2024"
publish = false
license = "MIT OR Apache-2.0"

[lib]
crate-type = ["cdylib"]

[dependencies]
zed_extension_api = "=0.7.0"
```

`license` is the license of the repository (O2). The one file `LICENSE` that an editor store asks for holds the MIT text; the repository holds both.

### 7.3 The Rust code and the binary

```rust
//! The Zed extension of Canoa: it finds the `canoa` binary of the project and starts `canoa lsp` (TOOL8, PRJ5).
use zed_extension_api::{self as zed, process, Architecture, LanguageServerId, Os, Result, Worktree};

/// The npm scope of the platform packages (`npm-and-vite.md`, section 3.1); the release job checks it.
const SCOPE: &str = "@canoa";
const NOT_FOUND: &str = "Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.";

struct Canoa;

/// The npm names of the platform and the processor (TOOL9), or `None` for a host with no platform package.
fn npm_platform() -> Option<(&'static str, &'static str, &'static str)> {
    let (os, arch) = zed::current_platform();
    let (platform, file) = match os {
        Os::Mac => ("darwin", "canoa"),
        Os::Linux => ("linux", "canoa"),
        Os::Windows => ("win32", "canoa.exe"),
    };
    let arch = match arch {
        Architecture::Aarch64 => "arm64",
        Architecture::X8664 => "x64",
        Architecture::X86 => return None,
    };
    Some((platform, arch, file))
}

/// Point 2: the binary of the platform package, at the four places where npm, pnpm, Bun and Deno put it in the worktree; an error when `node_modules/canoa` is there without it (`cli-and-projects.md`, section 9).
fn project_binary(worktree: &Worktree) -> Result<Option<String>> {
    let Some((platform, arch, file)) = npm_platform() else { return Ok(None) };
    let package = format!("{SCOPE}/cli-{platform}-{arch}");
    let root = worktree.root_path();
    let found = ["node_modules", "node_modules/.pnpm/node_modules", "node_modules/.bun/node_modules", "node_modules/.deno/node_modules"].into_iter().find_map(|folder| {
        let dir = format!("{folder}/{package}");
        worktree.read_text_file(&format!("{dir}/package.json")).ok()?;
        Some(format!("{root}/{dir}/{file}"))
    });
    if found.is_none() && worktree.read_text_file("node_modules/canoa/package.json").is_ok() {
        return Err(format!("{root}/node_modules/canoa has no package {package}. Run `npm install`, or set CANOA_BINARY."));
    }
    Ok(found)
}

/// Point 3: `canoa` on `PATH`, and the real binary behind it, which `canoa --exe-path` prints.
fn path_binary(worktree: &Worktree, env: &[(String, String)]) -> Option<String> {
    let found = worktree.which("canoa")?;
    let real = process::Command::new(&found)
        .arg("--exe-path")
        .envs(env.iter().cloned())
        .output()
        .ok()
        .filter(|out| out.status == Some(0))
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.lines().next().map(str::to_owned))
        .filter(|line| !line.is_empty());
    Some(real.unwrap_or(found))
}

impl zed::Extension for Canoa {
    fn new() -> Self {
        Canoa
    }

    fn language_server_command(&mut self, _id: &LanguageServerId, worktree: &Worktree) -> Result<zed::Command> {
        let env = worktree.shell_env();
        let from_env = env.iter().find(|(key, value)| key == "CANOA_BINARY" && !value.is_empty());
        let command = match from_env {
            Some((_, value)) => value.clone(),
            None => project_binary(worktree)?
                .or_else(|| path_binary(worktree, &env))
                .ok_or_else(|| NOT_FOUND.to_string())?,
        };
        Ok(zed::Command { command, args: vec!["lsp".into()], env })
    }
}

zed::register_extension!(Canoa);
```

This code was built for `wasm32-wasip2` with `zed_extension_api` 0.7.0 and Rust 1.100.1, with no warning of `cargo build` and of `cargo clippy`.

**The lookup in Zed** is the rule of PRJ5 as far as the API of Zed lets an extension read the project. The API gives `root_path`, `read_text_file`, `which`, `shell_env` and, with the capability of section 7.2, `process::Command`; it gives no `stat` and no real path (evidence `canoa-specs/survey/research-editors.md`, section 4.6). So (CD-editors-42):

1. `CANOA_BINARY` from the environment of the shell of the worktree (PRJ5, point 1).
2. The platform package of the project (PRJ5, point 2), at the root of the worktree, in four folders, in this order: `node_modules/@canoa/cli-<platform>-<arch>/`, where npm, Yarn with `node_modules` and the hoisted linker of Bun put it; `node_modules/.pnpm/node_modules/@canoa/cli-<platform>-<arch>/`, where pnpm hoists it (`hoist`, true by default); `node_modules/.bun/node_modules/@canoa/cli-<platform>-<arch>/`, where the isolated linker of Bun hoists it (`install.hoist`, true by default); `node_modules/.deno/node_modules/@canoa/cli-<platform>-<arch>/`, where Deno hoists it. The extension reads the `package.json` of that folder to learn that it exists, and returns the binary inside. When no folder has it and `node_modules/canoa/package.json` can be read, the extension stops with the message of `cli-and-projects.md`, section 9, which names `<root>/node_modules/canoa`, with the words ", or set CANOA_BINARY", because the API gives no real path. It does not walk up from a nested `canoa.json`. A project whose `node_modules` is not at the root of the worktree uses point 1 or point 3. A pnpm or Bun project that does not hoist (`hoist` or `install.hoist` set to false) sets `CANOA_BINARY`: the extension cannot see its platform package, and it stops at point 2, because `node_modules/canoa` is there. When the glibc fallback of `npm-and-vite.md`, section 4.3 applies, each folder is tried with the package name and then with `-musl` (PRJ5).
3. `canoa` on `PATH`, through `which` (PRJ5, point 3). The extension runs that file one time with the argument `--exe-path` and the environment of the shell of the worktree, and takes the first line of the output as the binary (`cli-and-projects.md`, section 9). When the run fails or prints nothing, the extension returns the file as it is; when that file is the launcher of the npm package, the launcher starts the binary, at the cost of one Node process.
4. Nothing found: the message of PRJ5, which Zed shows for the language server.

`SCOPE` is the scope of `npm-and-vite.md`, section 3.1; the test of the release job checks it, as it checks the constant of VS Code (section 6.3). Like VS Code, the extension holds no binary and downloads none: the binary is the one that PRJ5 finds (TOOL8). It never runs `node_modules/.bin/canoa`, and it starts Node only through the launcher of point 3. A machine without Node takes the executable from the GitHub Release of `canoa` (`npm-and-vite.md`, section 4.4) and puts it on `PATH` or names it in `CANOA_BINARY` (TOOL9, PRJ5). Zed starts language servers only in a trusted worktree (evidence `canoa-specs/survey/research-editors.md`, section 4.7).

Not measured yet: whether `read_text_file` reads a file inside a `node_modules` folder that `.gitignore` names, and whether it follows the links that pnpm, Bun and Deno make there. The test of the gate of M6 (section 7.6) uses examples installed with npm, with pnpm, with Bun and its isolated linker in a workspace, and with Deno. When Zed does not read there, point 2 finds nothing and does not stop, and the README tells the user to set `CANOA_BINARY` or to put `canoa` on `PATH`.

### 7.4 The language config

`languages/canoa/config.toml`:

```toml
name = "Canoa"
grammar = "canoa"
path_suffixes = ["cn", "canoa"]
line_comments = ["// "]
tab_size = 2
hard_tabs = false
brackets = [
  { start = "{", end = "}", close = true, newline = true },
  { start = "[", end = "]", close = true, newline = true },
  { start = "(", end = ")", close = true, newline = true },
  { start = "\"", end = "\"", close = true, newline = false, not_in = ["string", "comment"] },
  { start = "'", end = "'", close = true, newline = false, not_in = ["string", "comment"] },
  { start = "`", end = "`", close = true, newline = false, not_in = ["string", "comment"] },
]
```

Both suffixes map to the one language `Canoa`, whose documents the server gets with the language id `canoa` (section 7.2, rule 4; ID2, ID3, TOOL8). The brackets with `not_in` need the scopes of `overrides.scm` (section 7.5). `tab_size` is the two spaces of the format (`../language/grammar.md`, section 10.1).

The config also has `block_comment` and `documentation_comment`, so that Enter inside `/** */` continues the comment; the pair `/*`, ` */`; the pair `<`, `>` with `close = false`; `autoclose_before = ";:.,=}])>"`; and `completion_query_characters = ["#", "@"]` for `#if` and `@rust`.

References and rename need no entry. Zed shows semantic tokens and inlay hints only when the person sets `semantic_tokens` and `inlay_hints.enabled`, which are off by default, and an extension cannot set them. `editors/README.md` gives the settings. The legend of section 3.11 holds standard names only, so the extension has no `semantic_token_rules.json`.

### 7.5 The queries

The queries use the node names of `../language/grammar.md`, section 8.4: the kinds in snake_case, the named tokens and the fields. CI compiles each query against the generated parser (section 9.3).

**`highlights.scm`** is the table of `../language/grammar.md`, section 8.4, with the capture names of Zed. The lists of keywords and operators stand between the lines `; BEGIN GENERATED` and `; END GENERATED` and are generated (section 9). The rest is written by hand:

```scheme
(fn_decl name: (_) @function)
(call_expr . (name_expr) @function)
(call_expr . (member_expr name: (_) @function))
(type_decl name: (_) @type)
(enum_decl name: (_) @type)
(impl_decl name: (_) @type)
(extern_type_decl name: (_) @type)
(path_type) @type
((path_type . (ident) @type.builtin .)
  (#match? @type.builtin "^(int|float|bool|char|string|i8|i16|i32|i64|u8|u16|u32|u64|f32)$"))
(variant name: (_) @variant)
(variant_expr name: (_) @variant)
(variant_pattern name: (_) @variant)
(param (bind_pattern) @variable.parameter)
(param "self" @variable.special)
(self_expr) @variable.special
(member_expr name: (_) @property)
(field_decl name: (_) @property)
(record_field name: (_) @property)
(payload_field name: (_) @property)
(field_pattern name: (_) @property)
(labeled_stmt . (ident) @label)
(break_expr (ident) @label)
(continue_expr (ident) @label)
(mark) @attribute
(attribute_text) @attribute
[(string_lit) (char_lit) (template_text) "`"] @string
[(int_lit) (float_lit)] @number
[(line_comment) (block_comment)] @comment
(doc_comment) @comment.doc
(template_hole "${" @punctuation.special "}" @punctuation.special)
(raw_content) @embedded
```

An escape has no capture in Zed: `string_lit`, `char_lit` and `template_text` are tokens with no children (`../language/grammar.md`, section 8.4, rule 2 and the sentence after its highlight table). The field `name` stands also on Words that are not declared names (`../language/grammar.md`, section 8.4, rule 4; section 8.2, rule 3).

**`brackets.scm`**:

```scheme
("(" @open ")" @close)
("[" @open "]" @close)
("{" @open "}" @close)
(template_hole "${" @open "}" @close)
```

**`indents.scm`**:

```scheme
(block "}" @end) @indent
(record_expr "}" @end) @indent
(record_type "}" @end) @indent
(enum_decl "}" @end) @indent
(impl_decl "}" @end) @indent
(directive_body "}" @end) @indent
(match_expr "}" @end) @indent
(arg_list ")" @end) @indent
(param_list ")" @end) @indent
(array_expr "]" @end) @indent
```

**`outline.scm`**: one `@item` with its `@name` for each declaration, the items of the document symbols of section 3.7 as far as a query can select them:

```scheme
(fn_decl "fn" @context name: (_) @name) @item
(type_decl "type" @context name: (_) @name) @item
(type_decl (record_type (field_decl name: (_) @name) @item))
(enum_decl "enum" @context name: (_) @name) @item
(enum_decl (variant name: (_) @name) @item)
(impl_decl "impl" @context name: (_) @name) @item
(extern_type_decl "type" @context name: (_) @name) @item
(root (const_decl "const" @context (bind_pattern) @name) @item)
(root (let_decl "let" @context (bind_pattern) @name) @item)
(impl_decl (const_decl "const" @context (bind_pattern) @name) @item)
(root (if_directive (directive_body (const_decl "const" @context (bind_pattern) @name) @item)))
(root (if_directive (directive_body (let_decl "let" @context (bind_pattern) @name) @item)))
(test_decl "test" @context (string_lit) @name) @item
(doc_comment) @annotation
```

A `const` or a `let` is an item at the top level, in an `impl` and in a branch of a top-level `#if`, one level deep; a local `const` or `let` in a block is not, as in section 3.7. A field is an item only in the record type of a `type` declaration. Unlike section 3.7, a `fn` declared in a block is an item too, and a `const` with a pattern other than a Name is not.

**`overrides.scm`**: the scopes that `not_in` of the brackets of section 7.4 names. Without them, Zed closes a quote inside a string or a comment too:

```scheme
[(string_lit) (char_lit) (template_expr)] @string
[(line_comment) (block_comment) (doc_comment)] @comment.inclusive
```

`.inclusive` makes the scope of a line comment reach the end of its line, as in the queries of JavaScript in Zed (evidence `canoa-specs/survey/research-editors.md`, sections 4.4 and 4.5).

**`injections.scm`** (`../language/grammar.md`, section 8.4: not combined):

```scheme
((raw_text (raw_tag) @_tag (raw_content) @injection.content)
  (#eq? @_tag "ts") (#set! injection.language "typescript"))
((raw_text (raw_tag) @_tag (raw_content) @injection.content)
  (#eq? @_tag "rust") (#set! injection.language "rust"))
((raw_text (raw_tag) @_tag (raw_content) @injection.content)
  (#eq? @_tag "swift") (#set! injection.language "swift"))
((raw_text (raw_tag) @_tag (raw_content) @injection.content)
  (#eq? @_tag "kotlin") (#set! injection.language "kotlin"))
((attribute_text (attribute_tag) @_tag (attribute_content) @injection.content)
  (#eq? @_tag "ts") (#set! injection.language "typescript"))
((attribute_text (attribute_tag) @_tag (attribute_content) @injection.content)
  (#eq? @_tag "rust") (#set! injection.language "rust"))
((attribute_text (attribute_tag) @_tag (attribute_content) @injection.content)
  (#eq? @_tag "swift") (#set! injection.language "swift"))
((attribute_text (attribute_tag) @_tag (attribute_content) @injection.content)
  (#eq? @_tag "kotlin") (#set! injection.language "kotlin"))
```

Zed finds the injected language by its name, so the content of a `kotlin` raw text has colors only when a Kotlin extension is installed. `overrides.scm` is in 0.1, because the brackets of section 7.4 need it; the queries `textobjects.scm` and `runnables.scm` are [next]. (CD-editors-43)

**Run buttons and tasks.** `injections.scm` takes the tag of the raw text as the name of the language: Zed finds a language by its name or by a file suffix, so `ts`, `rust`, `swift` and `kotlin` need no table. `runnables.scm` puts `canoa-main` on a top-level `export fn main` and `canoa-test` on each `test`. `tasks.json` runs `canoa run`, `test`, `check`, `build` and `fmt` after a save of all files, in `$ZED_DIRNAME`, because the command looks for `canoa.json` upwards. A task cannot ask the extension for a binary, so each one runs a line of `sh` with the order of section 6.3: `CANOA_BINARY`, then `node_modules/.bin/canoa` in the folder or above it, then `canoa` on `PATH`. Zed joins the arguments of a task without quotes, so the file writes the quotes itself. On Windows this needs an `sh` on `PATH`; without one, tasks with the same tags in `.zed/tasks.json` replace them. The button of a test runs `canoa test $ZED_FILENAME:$ZED_ROW`, so it runs that test alone. (CD-editors-74)

### 7.6 Release

The extension is published by a pull request to `zed-industries/extensions`. The pull request adds the repository as a submodule over HTTPS, `git submodule add https://github.com/canoalang/canoa.git extensions/canoa`, at a commit of a branch, adds this entry to `extensions.toml`, and runs `pnpm sort-extensions`:

```toml
[canoa]
submodule = "extensions/canoa"
path = "editors/zed"
version = "0.1.0"
```

The key and `version` are the `id` and the `version` of `extension.toml` at that commit (section 7.2). Each later release is a pull request that moves the submodule to the commit of the release of `canoa` and sets `version`. The gate of M6 is that Zed opens a `.cn` file and a `.canoa` file of an example with diagnostics and completion (ROAD); its test uses examples installed with npm, with pnpm, with Bun and its isolated linker, and with Deno (section 7.3).

## 8. The tree-sitter grammar

The grammar comes at M6, written one time, after the syntax is frozen (TOOL8, R2-011). It is the full grammar: for text with no syntax error it builds the nodes of the parser of `canoa_syntax` (TOOL6), expressions included, with the names and the fields of `../language/grammar.md`, section 8.4. Text with a syntax error can parse with an `ERROR` node or a `MISSING` node of tree-sitter (TOOL8).

**The structural grammar.** Until the full grammar comes, the repository ships a structural one. It has the names of this section for declarations (`fn_decl`, `type_decl`, `enum_decl`, `impl_decl`, `test_decl`, `const_decl`, `let_decl`, `if_directive`, with the field `name`), for raw text and for attribute text. Everything else is a flat list of tokens and brackets. Every part of a declaration after its first word is optional, and line ends have no meaning, so unfinished code keeps the declarations around it. `const_decl` and `let_decl` stand only at the top level, in an `impl` and in a branch of an `#if` there. The scanner reads `type` as a keyword only before a name on its line, and `test` only before a string on its line. A string with no end stops at the end of its line. (CD-editors-75)

### 8.1 The files

| File | Content |
| --- | --- |
| `grammars/tree-sitter-canoa/grammar.js` | the grammar (section 8.2), written by hand |
| `grammars/tree-sitter-canoa/words.js` | the keyword and operator lists, generated (section 9) |
| `grammars/tree-sitter-canoa/src/scanner.c` | the external scanner (section 8.3), written by hand in plain C |
| `grammars/tree-sitter-canoa/src/parser.c`, `src/grammar.json`, `src/node-types.json`, `src/tree_sitter/parser.h`, `src/tree_sitter/alloc.h`, `src/tree_sitter/array.h` | the output of `tree-sitter generate`, committed (section 8.5) |
| `grammars/tree-sitter-canoa/tree-sitter.json` | the name `canoa`, the scope `source.canoa`, the file types `cn` and `canoa`, the version, and no bindings |
| `grammars/tree-sitter-canoa/test/corpus/*.txt` | the corpus tests (section 8.4) |
| `grammars/tree-sitter-canoa/LICENSE`, `README.md` | the license of the repository; what the grammar is and how to generate it |

The folder has no bindings for Node, Rust, Python, Go or Swift in 0.1: Zed compiles `src/` itself, and no other user needs a binding. (CD-editors-44)

### 8.2 The plan of `grammar.js`

```js
// grammars/tree-sitter-canoa/grammar.js (the frame; the rules follow the table below)
const words = require("./words.js");

module.exports = grammar({
  name: "canoa",
  word: ($) => $.ident,
  extras: ($) => [/[ \t\r\n\f\u00A0\uFEFF]/, $.line_comment, $.block_comment, $.doc_comment],
  externals: ($) => [$._line_end, $._body_mark, $.raw_tag, $.raw_fence, $.raw_content,
                     $.template_text, $.attribute_content, $._error_sentinel],
  reserved: { global: ($) => words.reserved, names: ($) => [] },
  conflicts: ($) => [[$.binary_expr, $.type_arg_list]],
  rules: {
    root: ($) => seq(repeat(seq($._top, $._end)), optional($._top)),
    _end: ($) => choice($._line_end, ";"),
    // ... one rule for each node kind of grammar.md, section 8.3
  },
});
```

The rules (CD-editors-45):

1. **Names.** The rule of a node kind is the kind in snake_case: `FnDecl` is `fn_decl`, `Root` is `root`, `TypeArgList` is `type_arg_list` (`../language/grammar.md`, section 8.4, rule 1). The named tokens are `ident`, `int_lit`, `float_lit`, `string_lit`, `char_lit`, `template_text`, `line_comment`, `block_comment` and `doc_comment` (rule 2). Keywords and punctuation are anonymous nodes with their text.
2. **Children.** The body of a rule is the row of the node in `../language/grammar.md`, section 8.3, written with the combinators of tree-sitter: a sequence is `seq`, `A | B` is `choice`, `X?` is `optional`, `X*` is `repeat`, `X+` is `repeat1`, `X,*` is `optional(list(X))` and `X,+` is `list(X)`, where `list(X)` is `seq(X, repeat(seq(",", X)), optional(","))`. A group (`Type`, `Pattern`, `Expr`, `Stmt`, `Item`) is a hidden rule `_type`, `_pattern`, `_expr`, `_stmt`, `_item` that is a `choice` of its kinds.
3. **Fields.** Only the fields of `../language/grammar.md`, section 8.4, rule 4: `name`, `type`, `value`, `body`, `condition`, `left`, `operator` and `right`. `name` stands on the declared name of a declaration, a variant, a `field_decl` and a `payload_field`; on the Word of a `member_expr` and of a `variant_expr`; on the last Word of a `variant_pattern` (`Rect` in `Shape.Rect`); and on the Word before `:` of a `record_field` and a `field_pattern`, or on their `ident` in the short form (`{ title }`). This is rule 4 of `../language/grammar.md`, section 8.4.
4. **Statement ends.** In each line-sensitive place of `../language/grammar.md`, section 4.1, the items and statements are separated by `_end`, the external `_line_end` or `;`, as in `root` above. A bracket place has no `_end`. A `fn` body is `optional(seq(optional($._body_mark), $.block))`, so that the scanner knows the place of rule 3 of section 4.2 (section 8.3).
5. **Words as names.** In the places of `../language/grammar.md`, section 3.4, rule 5 (the member name after `.` and `?.`, the name after a leading dot, a field name with `:`, a payload field name, the name of a function or a constant inside `impl`, the name before `as` in an import, the name of a mark), the rule is `reserved("names", $.ident)`, so a reserved word is taken there. Everywhere else `words.reserved` are not identifiers. Contextual words are anonymous tokens in their places and identifiers elsewhere, through the `word` rule.
6. **Precedence.** The binary and prefix operators take `prec.left` and `prec.right` with the levels of `../language/grammar.md`, section 6. A level `n` of that table has the tree-sitter precedence `20 − n`, so level 1 binds tightest.
7. **`>` and the joined operators.** As in the parser (`../language/grammar.md`, section 3.11, case 3), `>` is always a token of one character. `>=`, `>>` and `>>=` are `seq(">", token.immediate("="))`, `seq(">", token.immediate(">"))` and `seq(">", token.immediate(">"), token.immediate("="))` in the operator position. So `Map<string, Set<int>>` closes two lists.
8. **The one declared conflict** is `<` after a Name or the Word of a member access: the operator of a `binary_expr`, or the start of the `type_arg_list` of a call (`../language/grammar.md`, section 8.4, rule 7). The `call_expr` with type arguments has `prec.dynamic(1)`, so where both parses succeed, the call wins, as `../language/grammar.md`, section 3.11, case 4 says. Every other ambiguity of `../language/grammar.md`, section 7 is resolved with `prec` and `prec.dynamic`, and `tree-sitter generate` reports no other conflict.
9. **No rule for errors.** `ErrorNode` and `TsForm` have no rule (`../language/grammar.md`, section 8.4, rule 5). So the TypeScript forms of `../language/grammar.md`, section 9.4, among them `ts-multi-binding` (`let a = 1, b = 2`) and `ts-type-param-default` (`<T = int>`), parse with an `ERROR` node, and the language server, not the grammar, reports them.

### 8.3 The external scanner

`src/scanner.c` is plain C with no header other than `tree_sitter/parser.h`, `stdlib.h` and `string.h`, because Zed compiles it with wasi-sdk (`../language/grammar.md`, section 8.4, rule 6). Its state is one `uint32_t`: the length `n` of the fence of the raw text that is open, 0 when none; it serializes to 4 bytes.

The function `scan` takes the valid symbols and does the first of these that applies (CD-editors-46):

1. **Error recovery.** When `_error_sentinel` is valid, the parser is recovering: return false.
2. **`raw_content`**, when valid and `n > 0`: read up to the next run of exactly `n` backticks, or to the end of the file. A run of another length is content (FFI3). The token ends before the closing run. Empty content gives no token.
3. **`raw_fence`**, when valid and the next character is a backtick: read the run. With `n = 0`, it is the opening fence: set `n` to its length. Else it is the closing fence when its length is `n`: set `n` to 0; a run of another length is no token.
4. **`template_text`**, when valid and `_line_end` is not: read up to the next unescaped backtick, the next `${`, or the end of the file. A `\` takes the next character with it. Empty text gives no token. The end of a hole is the `}` of the rule `template_hole`; the parse state tells it from every other `}`, so the scanner keeps no stack of modes.
5. **`attribute_content`**, when valid: read up to the `)` that matches the `(` before it, counting nested parentheses and nothing else (`../language/grammar.md`, section 3.9). At the end of the file, no token.
6. **`raw_tag`**, when valid and `_line_end` is not: skip white space; read an identifier; it is a `raw_tag` only when it is `ts`, `rust`, `swift` or `kotlin` and a backtick follows at once (`../language/grammar.md`, section 3.8, rule 1). Otherwise no token, and the lexer of tree-sitter reads the identifier.
7. **`_line_end`**, when valid: mark the end here, so the token has no width. Skip spaces, tabs, line ends and comments, and note whether a line end was skipped. Stop with no token at a lone `/`, which is the division operator and continues the line. Give the token at the end of the file. Give it when a line end was skipped, unless `_body_mark` is valid and the next character is `{` (`../language/grammar.md`, section 4.2, rule 3), or the next token is in the continuation set of `../language/grammar.md`, section 4.2, rule 2.
8. Otherwise return false.

**The continuation set** as characters, for rule 7: a word `else`, `is`, `as`, `in`, `instanceof` or `#else` that no identifier character follows; `.` not followed by `..` (so `...` starts a statement, and `.`, `..<`, `..=` and `..` continue); `?`, `:`, `*`, `/`, `%`, `=`, `<`, `>`, `|` and `^` followed by anything; `!` followed by `=`; `&` followed by `&` or `=`; `+` and `-` followed by `=`. Every other character ends the statement: `+`, `-`, `&`, `!`, `~`, `(`, `[`, `{`, a backtick, a word, a literal.

The scanner reads only what a regular token cannot. Every other token is a token of `grammar.js`.

These rules were tested with tree-sitter 0.27.2 on a part of the grammar: a member chain over three lines with a comment between them continues; `+ tax` at the start of a line starts a statement; `return` alone on its line returns nothing; a `fn` body on the next line is the body; templates nest in holes with a plain `}`; a raw text with a fence of three backticks holds runs of one and two; a fence of four holds a run of three; two raw texts on one line give a missing statement end; a raw text with no closing fence gives a missing `raw_fence`; `reserved("names", ...)` takes `a.return` and rejects `const return = 1`.

### 8.4 Tests

1. **The corpus.** `test/corpus/` holds one file for each area: declarations, types, patterns, statements, expressions (one case for each level of `../language/grammar.md`, section 6), statement ends (each row of the table of `../language/grammar.md`, section 4.3), ambiguities (each case of `../language/grammar.md`, section 7.1), templates, raw text (each shape and each fence length), attributes and marks, and errors (TypeScript forms that give `ERROR`). Each case is the text and its expected tree in the format of `tree-sitter test`.
2. **The examples.** Every Canoa file of `examples/` and every case of the conformance suite that must compile parses with no `ERROR` and no `MISSING` node (section 9.3, check 3).
3. **The queries.** Each query of `editors/zed/languages/canoa/` compiles against the generated parser (section 9.3, check 2).

### 8.5 The committed parser

1. The generator is the tree-sitter CLI **0.27.2**, pinned exactly in CI. It writes ABI 15, its default.
2. `tree-sitter generate`, run in `grammars/tree-sitter-canoa/`, writes the files of `src/` named in section 8.1. They are committed, because Zed builds the grammar from the commit that `rev` names and does not run the generator (TOOL8; section 7.2).
3. A change of `grammar.js`, `words.js` or `src/scanner.c` is committed with the files that `tree-sitter generate` writes from it. CI fails otherwise (section 9.3, check 1).
4. The JavaScript runtime of `tree-sitter generate` is Node, as the CLI expects by default.

## 9. One source for keywords and operators

### 9.1 The tables

`canoa_syntax` holds the only lists of keywords and operators: `KEYWORDS: &[(&str, SyntaxKind, WordClass)]` and `OPERATORS: &[(&str, SyntaxKind)]`, with `WordClass { Reserved, Contextual, Later, TypeScript }` (`architecture.md`, section 6.1, CD-architecture-15). The classes are those of `../language/grammar.md`, section 3.4.

### 9.2 The generated files

A test of `canoa_syntax`, `editor_lists`, writes each generated part with `expect_file!` of `expect-test`: it fails when a committed file differs, and `UPDATE_EXPECT=1 cargo test -p canoa_syntax` writes the new file (`architecture.md`, CD-architecture-15). (CD-editors-47)

| File | Generated part | Lists |
| --- | --- | --- |
| `editors/vscode/syntaxes/canoa.tmLanguage.json` | the values of `repository.keywords` and `repository.operators`; the test reads the file with `serde_json`, replaces the two values, and writes the whole file with two spaces of indentation, sorted keys and a line end at the end | in `keywords`, first the patterns of the `Contextual` words except the four tags, as section 6.5 gives them, then one `match` for each scope of the table of `../language/grammar.md`, section 8.4, in the order of its rows, with the `Reserved` words of that scope, and `#if` and `#else` at the end of the pattern of `keyword.control.canoa` (section 6.5); in `operators`, the Canoa operators, each escaped for Oniguruma |
| `grammars/tree-sitter-canoa/words.js` | the whole file: `module.exports = { reserved: [...], contextual: [...], operators: [...] }` | `reserved`: the `Reserved` words except `_`, `true`, `false`, `null` and `self`, which are rules of their own; `contextual`: the `Contextual` words except the four tags; `operators`: the Canoa operators of `OPERATORS` |
| `editors/zed/languages/canoa/highlights.scm` | the lines between `; BEGIN GENERATED` and `; END GENERATED` | `[ ... ] @keyword` with the `Reserved` words except `_`, `true`, `false`, `null` and `self`, the contextual keywords `from`, `of`, `type` and `test`, and `#if` and `#else`; `["true" "false"] @boolean`; `"null" @constant.builtin`; `[ ... ] @operator` with the Canoa operators; the brackets and the delimiters of `../language/grammar.md`, section 8.4 |

Rules:

1. **Which words.** The words for later and the TypeScript words are in no generated list: they have no keyword scope (`../language/grammar.md`, section 8.4), and the tree-sitter grammar reads them as identifiers or as part of an `ERROR`.
2. **Which operators.** `OPERATORS` holds every token of the table of `../language/grammar.md`, section 3.10: the operators, the punctuation, and `#if` and `#else` (`architecture.md`, section 6.1). "The Canoa operators" are its entries without three groups: the TypeScript tokens of that table (`===`, `!==`, `**=`, `&&=`, `||=` and `..`), which only the parser of `canoa_syntax` reads, to report them; the punctuation `(` `)` `[` `]` `{` `}` `,` `;` `:` `.` `?.` and `@`; and `#if` and `#else`, which take the scope and the capture of a keyword (`../language/grammar.md`, section 8.4). A query that names a token that the grammar does not have does not compile (section 9.3).
3. **The scope map.** The test holds the map from each `Reserved` and `Contextual` word to its TextMate scope and its Zed capture, by the tables of `../language/grammar.md`, section 8.4. `_` maps to no scope and no capture, and the four tags map to the scope of the tag in `raw` (section 6.5) and to no capture. The test asserts that every such word of `KEYWORDS` has exactly one entry and that the map names no other word. So a new keyword fails the test until it has its scope. (CD-editors-47)
4. **The punctuation** of the second group of rule 2 is no operator. The TextMate grammar writes it by hand in `punctuation` (section 6.5). The generated part of `highlights.scm` holds it as two fixed lines, by the rows of `../language/grammar.md`, section 8.4: `["(" ")" "[" "]" "{" "}"] @punctuation.bracket` and `["," ";" ":" "." "?."] @punctuation.delimiter`. `@` takes its color from `(mark) @attribute`.
5. **The order.** Each generated list of words is sorted by code point. The operators are sorted longest first, then by code point, so that a regular expression takes the longest token.

### 9.3 The three CI checks

The job "editors" runs on Linux x64 (TEST6) on every pull request. It fails when any of these fails (TOOL8, R2-011):

1. **A generated file is out of date.** `cargo test -p canoa_syntax` fails when a generated list differs from `KEYWORDS` and `OPERATORS` (section 9.2). Then, in `grammars/tree-sitter-canoa/`, `tree-sitter generate` runs, and `git diff --exit-code -- src/` fails when the committed parser differs from what `grammar.js`, `words.js` and `src/scanner.c` give.
2. **A query does not compile.** For each file `q` of `editors/zed/languages/canoa/*.scm`: `tree-sitter query -p grammars/tree-sitter-canoa q examples/hello.cn`. A query that names a node or a field that the generated parser does not have ends with the exit code 1 ("Query compilation failed"; measured with 0.27.2).
3. **An example parses with an `ERROR` or a `MISSING` node.** `tree-sitter parse -q -p grammars/tree-sitter-canoa` on every `.cn` and `.canoa` file of `examples/` and of the conformance cases that must compile. The command ends with the exit code 1 when a file has an `ERROR` or a `MISSING` node (measured with 0.27.2). A `MISSING` node is a syntax error too, so it fails the check. (TOOL8; CD-editors-48)

The same job runs `tree-sitter test` (section 8.4) and the grammar tests of VS Code (section 6.9).

## 10. Budgets

1. **Tier 1.** From an edit of one function body in a file of 2,000 lines to the diagnostics of that file: 50 ms. This is the one number of TEST4 for the path from an edit to the diagnostics, and TOOL7 and the gate of M4 cite it. The compiler benchmark of `testing.md`, section 12.6 measures it (section 5.2, point 1).
2. **The idle time** before a tier-2 job is 100 ms (`architecture.md`, section 13.4, CD-architecture-42). It is a wait, not a budget.
3. **The engine** has a time limit of 2 seconds for each question (section 4.3). It is a limit, not a budget.
4. The other features have no number in 0.1. Each runs `build` with `Files::One` and `Goal::Check` on a snapshot whose memo cells the edit left warm (`architecture.md`, section 12.5), so it costs about one tier-1 pull. Hover with native signatures and `source.fixAll.canoa` cost more: the first needs the facts of step 4, the second up to 16 rounds.

## 11. Stage notes

| Part | Stage | Step of ROAD |
| --- | --- | --- |
| The process, the loop, sync, snapshots, cancelled requests and later changes, the two tiers, positions, capabilities (section 2) | [0.1] | M4 |
| The first set of features (sections 3.1 to 3.9) | [0.1] | M4 |
| The second set of features: references, rename, semantic tokens, inlay hints (sections 3.10 to 3.12) | [0.1] | after M4 |
| The features of a whole project and of navigation (sections 3.14 to 3.17) | [0.1] | after M4 |
| The scenes in memory and the session of the gate of M4 (section 5) | [0.1] | M4 |
| The VS Code extension (section 6) | [0.1] | M4 |
| The tree-sitter grammar and the generated lists of `grammar.js` and `highlights.scm` (sections 8 and 9) | [0.1] | M6 |
| The Zed extension (section 7) | [0.1] | M6 |
| The TypeScript engine (section 4), not a gate of 0.1 | [0.1] | M7 |
| The TypeScript engine when lab L4 fails or M7 is not done at the release (section 4.1, rule 3) | [next] | |
| Pushed diagnostics for clients without pull (section 2.6) | [next] | |
| Bindings of the tree-sitter grammar for other programs, and a WebAssembly build of it for the site (section 8.1) | [later] | |

## 12. Chapter decisions and problems

### 12.1 The chapter decisions

| Id | Rule | Section |
| --- | --- | --- |
| CD-editors-1 | `canoa lsp` takes no argument except `--stdio`, which it ignores; any other argument ends it with exit code 2. | 2.1 |
| CD-editors-2 | The server holds one workspace for each root package: the owner of a file is the nearest `canoa.json` above it; a text goes to every workspace whose build unit holds it; a request is answered from the workspace of the owner. | 2.2 |
| CD-editors-3 | A loose file (no owner, outside the build unit of its owner, or a URI scheme other than `file`) gets only syntax errors and formatting, and one message says why. | 2.2 |
| CD-editors-4 | Only the URI scheme `file` names a source file; the path is the decoded URI, with no link followed. | 2.2 |
| CD-editors-5 | Diagnostics are pulled only; a client without pull gets one message; pushed diagnostics are [next]. | 2.6 |
| CD-editors-6 | `resultId` is a counter of the file; an equal list with an equal id answers `unchanged`. | 2.6 |
| CD-editors-7 | A tier-2 job covers the open files of one workspace; one job runs at a time, workspaces in the order they were made. | 2.6 |
| CD-editors-8 | The diagnostics of a `canoa.json` are pulled when it is open; otherwise one `showMessage` names the first project error in the order of `architecture.md`, section 5.5; a warning gives no message. | 2.6 |
| CD-editors-9 | A label in a declaration file is dropped from `relatedInformation`. | 2.6 |
| CD-editors-10 | The server takes UTF-8 when the client offers it, else UTF-16. | 2.7 |
| CD-editors-11 | The capabilities of the table of section 2.8 and no others. | 2.8 |
| CD-editors-12 | Hover and completion write a type with the one function that writes types in messages. | 3.1 |
| CD-editors-13 | The head of a declaration is its source text up to the end of its signature, with white space made single and comments removed. | 3.1 |
| CD-editors-14 | The eleven contexts of completion, from the tree, with their offers and their order; an item with the label and the kind of an earlier item is left out. | 3.3 |
| CD-editors-15 | The expected type of completion is the one that the checker gives to the place, from `expected_types`; an operand of a comparison takes the type of the other operand, and a condition is a `bool`. | 3.3 |
| CD-editors-16 | Resolve runs completion again on the same version and adds the doc comment. | 3.3 |
| CD-editors-17 | The contents of a hover: a `canoa` fence with the head line, the doc text, the native signatures. | 3.4 |
| CD-editors-18 | The native line of each target is the text of `Snapshot::native_head`, marks included, in one fence; a non-`public` `extern` declaration gets it from the same path as the recorded API (`../language/interop.md`, section 10.2, rule 6); a target with no entry shows nothing. | 3.4 |
| CD-editors-19 | With an error in the build unit, the hover shows one line in place of the native signatures. | 3.4 |
| CD-editors-20 | Go to definition answers `null` for a target in a declaration file. | 3.5 |
| CD-editors-21 | Signature help: one signature, the active parameter by commas, `...` stays active. | 3.6 |
| CD-editors-22 | The kinds, ranges, selection ranges and children of document symbols. | 3.7 |
| CD-editors-23 | Formatting answers one minimal edit, `null` on a syntax error, and ignores the options. | 3.8 |
| CD-editors-24 | `source.fixAll.canoa` is offered when its kind passes the `only` filter by the prefix rule of LSP 3.17, and runs the rounds of `canoa fix` on a copy of the workspace; a fix with an edit in another file is skipped. | 3.9 |
| CD-editors-25 | The messages when the engine is off, and an engine that is off never stops other features. | 4.2, 4.8 |
| CD-editors-26 | The engine starts after the first stage-B job of its root package, and is not started again in a session after it ends. | 4.2 |
| CD-editors-27 | A question to the engine has a time limit of 2 seconds. | 4.3 |
| CD-editors-28 | Before a question, the server writes the generated file of the current text into the check folder with a `WritePlan` of that one file that it makes itself, never with `plan_writes`; a completion after `.` uses the probe word `x`, or `x()` where `x` gives an error. | 4.4 |
| CD-editors-29 | Signature help on both wires comes from `typeToString` of the callee type; parts that are properties are dropped; in raw text the call is found from the characters. | 4.6, 4.7 |
| CD-editors-30 | Scenes call `serve(connection, ServeOptions { idle: Idle::Manual })` with a connection in memory; `canoa/idle` and `canoa/batch` make them deterministic. | 5.1 |
| CD-editors-31 | The VS Code extension has no setting for the path of the binary. | 6.2 |
| CD-editors-32 | The VS Code extension does not turn on format on save. | 6.2 |
| CD-editors-33 | In Restricted Mode the VS Code extension starts no server. | 6.3 |
| CD-editors-34 | In VS Code, the manifest folder of PRJ5 is the folder of the `canoa.json` that owns the first open Canoa document with the scheme `file`; a `node_modules/canoa` without the platform package stops the lookup with the message of `cli-and-projects.md`, section 9; a `canoa` on `PATH` is run one time with `--exe-path`. | 6.3 |
| CD-editors-35 | The VS Code extension holds no binary; it is one VSIX for all platforms. | 6.3 |
| CD-editors-36 | The TextMate patterns of the contextual keywords, with the word as group 1, and the order of the top-level patterns that puts member names and function names before keywords and type names after them. | 6.5 |
| CD-editors-37 | The three TextMate rules of raw text for each tag, whose block `while` ends at every line that starts with a backtick, and content scopes named with the language ids of VS Code. | 6.5 |
| CD-editors-38 | The snippets. | 6.7 |
| CD-editors-39 | `schemas/canoa.schema.json` is the copy of the JSON Schema of `cli-and-projects.md`, section 5.5; a test keeps it equal to the reader of `canoa.json`. | 6.8 |
| CD-editors-40 | The extensions take the version of the release of `canoa`; a pre-release makes no release of them. | 6.10 |
| CD-editors-41 | The Zed extension declares one capability, `process:exec` of any command with the one argument `--exe-path`, and downloads no file; when the run is refused, it starts the file on `PATH` as it is. | 7.2 |
| CD-editors-42 | The lookup of the binary in Zed: `CANOA_BINARY`; the platform package at four places under the root of the worktree, with the message of `cli-and-projects.md`, section 9 and the words "or set CANOA_BINARY" when `node_modules/canoa` is there without it; `PATH`, through `canoa --exe-path`. | 7.3 |
| CD-editors-43 | The injections of Zed take the tag of the raw text as the name of the language; `overrides.scm`, `textobjects.scm`, `runnables.scm` and `tasks.json` are in 0.1. | 7.5 |
| CD-editors-44 | The tree-sitter folder has no bindings in 0.1. | 8.1 |
| CD-editors-45 | The rules of `grammar.js`: names, children, fields (with the Words that carry `name`), statement ends, words as names, precedence, `>`, the one conflict, no rule for errors. | 8.2 |
| CD-editors-46 | The algorithm of the external scanner. | 8.3 |
| CD-editors-47 | The generated parts of the three editor files, the lists they hold and their order; the Canoa operators are `OPERATORS` without the TypeScript tokens, the punctuation, `#if` and `#else`; the scope map test. | 9.2 |
| CD-editors-48 | A `MISSING` node fails the check of the examples, as an `ERROR` node does. | 9.3 |
| CD-editors-49 | Now in TOOL5 (R5-112): `codeDescription.href` is `https://canoalang.org/errors/<code>`; a code CN0xxx has none. | 2.6 |
| CD-editors-50 | One stage-B queue for all workspaces and one stage-B job at a time; a root package whose `tsc` cannot run gets the one warning `typescript-not-checked` on its root `canoa.json`. | 2.6 |
| CD-editors-51 | One edit counter for each workspace; a result is current while the counter keeps the value that its job recorded. | 2.4, 2.6 |
| CD-editors-52 | A new text of a `canoa.json` runs the discovery of section 2.2 again for its workspace. | 2.2 |
| CD-editors-53 | From Canoa to the engine, the entry that holds or ends at the offset, the shortest one; from the engine to Canoa, a span maps only inside one `Raw` entry or one entry whose two ranges have the same length. | 4.5 |
| CD-editors-54 | In the content of a raw text, the word at an offset is the run of TypeScript name characters that holds it or ends at it. | 3.1 |
| CD-editors-55 | The time of the gate of M4 is the row of the compiler benchmark of `testing.md`, section 12.6; the session script checks the features, not the time. | 5.2, 10 |
| CD-editors-56 | What one name is: `#if` twins, the type parameters of an `impl`, the fields of equal inline record types, an alias and its export, the two names of a shorthand. | 3.10 |
| CD-editors-57 | A rename writes `{ a: b }` or `{ b: a }` for a shorthand, changes an alias only in its file, and never changes target text: it stops when that text holds the old or the new name. | 3.10 |
| CD-editors-58 | A rename is answered only when a build of a copy of the workspace proves that no name changes its meaning; a refusal is `RequestFailed` (-32803) with the reason; it runs in every open root package that holds the file. | 3.10 |
| CD-editors-59 | Semantic tokens for names only, with a legend of ten types and three modifiers of LSP 3.17. | 3.11 |
| CD-editors-60 | Which types, parameter names and copies an inlay hint shows. | 3.12 |
| CD-editors-61 | The end of a tier-2 job refreshes the inlay hints and the semantic tokens. | 2.6 |
| CD-editors-62 | In a record literal and a record pattern, completion offers the fields that are not there yet, first those that a literal must write. | 3.3 |
| CD-editors-63 | Completion at a place with no name yet reads a copy of the text with a temporary name there. | 3.3 |
| CD-editors-64 | The items whose value fits the expected type come first; no name that the file has is left out for its type. | 3.3 |
| CD-editors-65 | Completion offers the names that other modules export, and the `std` name spaces, and adds their import; at most 100, chosen by the word and the expected type. | 3.3 |
| CD-editors-66 | The packages inside a workspace folder have a workspace from the first question about a whole project; at most 32, the nearest first. | 2.2 |
| CD-editors-67 | `workspace/diagnostic` reports every file with a diagnostic, also one that is not open, from the workspace of its owner. | 3.2 |
| CD-editors-68 | A name that does not exist has the quick fixes of its import, else of at most three near names; none is a safe fix. | 3.9 |
| CD-editors-69 | Go to type definition gives the declarations inside optionals, collections and results. | 3.14 |
| CD-editors-70 | Folding and selection read the tree only. | 3.15 |
| CD-editors-71 | Symbols of the project match the letters of the query in their order; at most 1,000 for each root package. | 3.16 |
| CD-editors-72 | A file or a folder that moves keeps every import, in every root package. | 3.17 |
| CD-editors-73 | The VS Code extension has commands, tasks, a code lens on `main`, a Test Explorer that reads `canoa test --message-format json`, and a status item; a `canoa.json` in the workspace activates it. | 6.11 |
| CD-editors-74 | The tasks of Zed run in `$ZED_DIRNAME` through `sh`, with the compiler of the project before the one on `PATH`, and a test button runs one test; `.zed/tasks.json` with the same tag replaces them. | 7.5 |
| CD-editors-75 | A structural grammar ships before the full one and uses its names where it has the same node. | 8 |
| CD-editors-76 | Completion gives the modules, the names and the members of other languages: `canoa_ide` names the question, and `canoa_host` answers from the packages on the disk, with no tool of the target. | 3.18 |
| CD-editors-77 | `:` and `/` are trigger characters too, and answer the empty list outside a specifier and a raw text. | 3.18 |
| CD-editors-78 | The engine starts when a file opens, and answers a question about names on a text of its own at the path of the generated file. | 2.6, 4.4 |
| CD-editors-79 | For a question to the engine, functions with an error elsewhere get an empty body, a member that fits no place stands alone, and private functions that nothing uses are printed. | 4.4 |
| CD-editors-80 | Hover and definition work on the names of other languages: `canoa_host` gives the head, the comment and the source place of a declaration of Rust and Swift, and the engine those of TypeScript. | 3.18, 4.7 |
| CD-editors-81 | The names of Kotlin have a definition and documentation from the source archives of the JDK, the Android SDK and Gradle, by a copy of the file in the cache folder; the `kotlin.Metadata` decides which functions are public and their names, and a hover shows each overload. | 3.18 |
| CD-editors-82 | In a raw text of Kotlin, the members of a value have the extensions that every file has for its type; the types that no class file holds, as `String` and `List`, come from the `.kotlin_builtins` files of the standard library, so a `string` and an array have members; and the names of every file include `java.lang` and all the packages that Kotlin imports by default. | 3.18 |
| CD-editors-83 | In a raw text of Kotlin, a head is the declaration as the `kotlin.Metadata` has it; the members include the extensions that the file imports, by their local names; and an extension of a type with type arguments, as `Iterable<Int>`, is left out where the item is another type that the compiler knows. | 3.18 |
| CD-editors-84 | A constant of Kotlin and a type alias have the head of the metadata, and `PI` is a name of `kotlin.math`; an item of a type argument is compared with `?`, `*`, a type with type arguments and the bound of a type parameter; and a class with no source on the disk has its definition in a file with its declarations. | 3.18 |
| CD-editors-85 | A value of a raw text of Rust, Swift or Kotlin has members when the declarations tell its type: a local with a written type or a value, a name in a pattern, the variable of a loop, the parameter of a function or of a lambda, and the result of a call, an index or a field; each step takes the type that the head of the declaration writes, with the type arguments of the value in place of its parameters. A step that no declaration tells, functions with one name that give different types, and a declaration in an unknown form give no names. A static getter of Java is a function in Kotlin, `Locale.getDefault()`, and no property. |
| CD-editors-86 | A value of a raw text of Rust, Swift or Kotlin that operators or branches make has members too: `a + b` of numbers and of texts, a comparison, a cast with `as`, `if`, `match`, `when`, `switch` and `a ? b : c`, when both sides or all the branches have one type; types with operators of their own have none. A part of a pattern takes its part of `(a, b)`. A function of Rust with a function type in its type parameters, as `bool::then`, is a member, and a call of Kotlin takes each function of a module with its name, as `mutableListOf(1)`. |
| CD-editors-87 | A name in the braces of a pattern of Rust, as `Point { x, y }`, hides the older ones in every place that takes a pattern: a `let`, also with its type, an `if let`, an arm, a loop and the parameters of a closure. It has no names, since the text does not tell the types of the fields. A character of Rust or Kotlin that is a mark, as `'{'` or `'"'`, is a character and opens nothing. |
| CD-editors-88 | A name in the braces of a pattern of Rust hides the older ones in the parameters of a function too, and the parameters of a closure can stand on lines of their own. |
| CD-editors-89 | The parameters of a closure of Rust hide the older names at any length. A name in a list of more than 2,000 characters has no suggestions. |
| CD-editors-90 | A closure of Rust ends at the comma after its value, too: `f(|x| x, …` and the next arm of a `match` see the older names. A closure whose parameters have no last bar takes none of the next closure. |
| CD-editors-91 | A name in the condition of an arm of a `match` in Rust is a use, `A if x => x`, and its pattern and its condition can stand on lines of their own. The names of `if let` in the condition last until the arm ends. |
| CD-editors-92 | An `if` in the value of an arm of a `match` in Rust is not the condition of the next arm, also after `match`, a label or `..`: `A => match if a { b } else { c } { _ => 1 }, B(x) => x`. |
| CD-editors-93 | In an arm of a `match` in Rust, a block in the condition can go on with any sign, `A if { a } \| x => x`, and a pattern can end in types, `A::<u8> if x`, or in a comma, `Some(x,)`. A `|` before the first pattern starts no closure. |
| CD-editors-94 | A closure in Rust can be the value of a field, `Point { x: \|a\| b }`. |
| CD-editors-95 | A name in a pattern with a type has its part of the type, in a closure, a function and a `let`, also over lines: `\|(a, b): (u8, f64)\| b`. A part `[String: [Int]]` of a tuple in Swift is a dictionary, and a type with a raw pointer in Rust gives the pattern no names. A type of more than 2,000 characters or of more than 100 different words has none. |
| CD-editors-96 | In raw Rust, a closure on the line after the block of a statement, or after an attribute, has its own parameters: `if a { }`, and then `\|b\| b`. A field of a pattern that starts with a bar starts no closure: `Foo { a: \| A(v), b: \| B \| C }`. |
| CD-editors-97 | The places of a raw text that declare a type are found once for each question, so a type with many words stays fast, and a type that the text declares has no names of a package, however far its declaration is. |
| CD-editors-98 | In raw Rust, the names that a `use` takes come from its path, also with braces, with `as` and over lines: after `use std::path::{Path, PathBuf};`, `PathBuf` is that of `std::path`. They are nearer than an import of the file, and one of a module that is not known has no names. A `use` is for the whole block that has it, and not for a value from outside that block. |
| CD-editors-99 | The files that a module imports by a relative path, `rust:./file.rs`, `swift:./file.swift`, `kotlin:./file.kt` and `ts:./file.ts`, have suggestions like a package, with no tool and no package of the target: the files in a specifier, the names in the braces and in raw text, the members, hover and definition. The server reads the file on the disk. |
| CD-editors-100 | In `extern fn … from "./file"`, the path has suggestions: the files of every target next to the module, with no extension, and the folders. The definition at the name of the function or at the path gives the function in the file of each target that uses it, or the start of a file that does not declare it. |

### 12.2 Problems in the decisions and the foundation chapters

1. **One workspace for each process.** Resolved: `architecture.md`, sections 12.2, 12.8 and 13.4 and TOOL7 follow section 2.2 (R5-105).
2. **`DocSymbol` has no kind and no name span.** Resolved: `architecture.md`, section 4.4 gives `DocSymbol` its kind and name span (R5-106).
3. **`Completion` has no filter text.** Resolved: `architecture.md`, section 4.4 gives `Completion` its filter text (R5-106).
4. **No copy of a workspace.** Resolved: `Workspace::fork` is in `architecture.md`, section 12.2 (R5-107).
5. **The native signature of an `extern` declaration that is not `public`.** Resolved: `Snapshot::native_head` is in `architecture.md`, section 11.5; `../language/interop.md`, section 10.2, rule 6 covers an `extern` declaration that is not `public` (R5-108).
6. **Escapes in the highlight table.** Resolved: `../language/grammar.md`, section 8.4 gives an escape no capture (R5-109).
7. **The end of a hole in the scanner.** Resolved: Rule 6 of `../language/grammar.md`, section 8.4 makes the `}` of a hole a plain token (R5-109).
8. **The field `name`.** Resolved: Rule 4 of `../language/grammar.md`, section 8.4 lists the Words that carry `name` (R5-109).
9. **`MISSING` nodes.** Resolved: TOOL8 names the `ERROR` node and the `MISSING` node (R5-109).
10. **PRJ5 in Zed.** Resolved: PRJ5, TOOL8 and TOOL9 state the binary lookup in Zed (R5-104).
11. **UTF-16 only in section 12.8.** Resolved: `architecture.md`, section 12.8 says UTF-8 or UTF-16 columns for the editor, and TOOL7 states the choice (R5-110).
12. **No entry for scenes.** Resolved: `architecture.md`, section 4.4 gives `canoa_lsp::serve` for scenes (R5-106).
13. **`Child` cannot stop.** Resolved: `Child::stop(self, wait: Duration)` is in `architecture.md`, section 13. A question past its time limit keeps the engine on (section 4.3; R5-106).
14. **The reverse lookup at the end of a word.** Resolved: `architecture.md`, section 14.3 takes the shortest entry that holds the offset or ends at it, then the one that holds it, then the last in the order of the map (CD-editors-53; R5-111).
15. **Where the Zed extension takes the executable.** Resolved: PRJ5, TOOL8 and TOOL9 specify the lookup; machines without Node take the release executable and set `PATH` or `CANOA_BINARY` (R5-104).
16. **The `$id` of the schema.** Resolved: `cli-and-projects.md` gives its schemas the host `canoalang.org` of ID1.
17. **No address for the pages of the codes.** Resolved: TOOL5 gives the address of the page, `https://canoalang.org/errors/<code>` (R5-112).
18. **`ContentModified` for a change in the queue.** Resolved: TOOL7 answers such a request on its own snapshot and never sends `ContentModified` for a change in the queue; section 2.5, rule 2 and `architecture.md`, section 13.4, point 4 follow (R5-113).
20. **When stage B runs.** `architecture.md`, section 3.2 says that stage B "runs when ... the project has a `typescript` package", and some lines later that stage B gives a note when the project has no `typescript` package. `../language/diagnostics.md`, section 7.12 makes that note the warning `typescript-not-checked` (CD-diagnostics-29). This chapter runs the job with no `typescript` package and gives the warning (section 2.6, rule 6; CD-editors-50). Proposal: section 3.2 says "It runs when the build unit has the target `ts` and steps 1 to 3 gave no error; with no runnable `tsc` it gives only the warning `typescript-not-checked`." Resolved by R5-081: TOOL2, G6 and FFI11 start the stage on the target `ts`, as `architecture.md`, section 3.2 does.
21. **The files that the server writes.** TOOL7 lets the server write only the tool folder `.canoa/check/ts/`. FFI11 has the server run the same TypeScript stage as `canoa check`, and that stage writes `.canoa/tsconfig.json` before it runs `tsc` (`cli-and-projects.md`, section 10.1, CD-cli-40; `npm-and-vite.md`, section 10.3, CD-npm-42). The reason: the tsconfig of the check folder extends the project `tsconfig.json`, which in a Vite project extends `.canoa/tsconfig.json`, and a fresh clone has no such file, so `tsc` fails with TS5083. This chapter follows FFI11 (section 2.1, rule 5; section 2.6, rule 6). `architecture.md`, section 4.1 already lets `canoa_lsp` write that file. Resolved: TOOL7 says so (changed in the chapter review; ruling R5-099).

