# Tutorial: Concepts and Language Forms

**Draft for educational review.** Numbers and topic placement may change.
Return to the [learning plan](../SKADI_TUTORIAL_EN.md).

"Introduced" means the first explanation or necessary brief encounter.
"Deepened" means revisiting an idea through a new task. For example, T04 needs
`new Text name = input(...)` for its first conversation; T05 explains its parts.

Forms use their exact spelling in code. `new`, `if`, and `fn` are language
syntax; `Int` and `Text` name types; `input` and `output` are builtins;
`quick-run` and `doctor` are CLI commands. They should not all be called
"keywords". Tags help find topics and are not Skadi syntax. RU and EN share tags.

| Topic | Introduced: concepts and forms | Deepened | Tags |
|---|---|---|---|
| T01 | Program, source code, language, compilation, execution; Skadi and AI | No prerequisites | `#orientation #language #ai` |
| T02 | Terminal, command, flag, argument, working directory, path; shell `cd` | Launching a program | `#terminal #commands #paths` |
| T03 | Editor, file extension, installation; CLI `doctor` | Commands and working directory | `#setup #editor #cli` |
| T04 | Briefly: operator, variable, type (`Int/Float/Bool/Text`); `+ - = ==`; call, argument, text literal, statement order; `input/output`, `new Text`, CLI `quick-run` | File and launch command | `#first-program #console #text #variables #expressions` |
| T05 | Detailed declaration and assignment; numeric and boolean literals; `true/false` | Name, value, type, `new`, `Int/Float/Bool/Text`, `=`, printing values | `#variables #types #literals` |
| T06 | Text length and search; `len`, `concat`, `contains`; bytes and UTF-8 as a measurement boundary | `Text`, literals, console I/O | `#text #console #encoding` |
| T07 | Expression, precedence, parentheses; `* / div mod`, `!= < > <= >=` | Initial arithmetic and comparison (`+ - ==`), assignment, numeric types | `#expressions #arithmetic #comparison` |
| T08 | Condition, branch, block; `if`, `else`, `and`, `or`, `not` | Booleans and comparisons | `#conditions #branching #logic` |
| T09 | Repetition, counter, termination condition; `while` | `if`, updating a variable, blocks | `#loops #termination` |
| T10 | Collection, element, zero-based index; `ElementType List`, `[]`, `push` | `len`, `while`, types and assignment | `#lists #indexing #loops` |
| T11 | Element traversal; `iterate ... as ...` | Lists and element versus index | `#iteration #lists` |
| T12 | User-defined function, parameter, result, call; `fn`, `returns`, `return` | Arguments and types | `#functions #parameters #results` |
| T13 | Decomposition, function responsibility, local variable, basic scope | Parameters, results, functions and blocks | `#decomposition #scope #functions` |
| T14 | Sorting criterion and simple swap-based sorting | Input, `Text List`, `len`, indexed updates, loops, functions | `#practice #sorting #console` |
| T15 | Struct, field, method, instance; `struct`, `my`, `.` access | Related values and functions | `#structs #methods #data-model` |
| T16 | Immutable value; `constant` | Declaration and assignment | `#constants #variables` |
| T17 | `Char`, `Path`, `i8/i16/i32/i64`, `u8/u16/u32/u64`, `f32/f64`; width and range | Type choice and literals; checked conversions are explained in T20 | `#types #paths #numeric-width` |
| T18 | Value-based selection; `when`, `is` | Branching and comparisons | `#branching #states` |
| T19 | Named variants, discriminant; `label`, `tag` | Types and `when/is` | `#labels #tags #states` |
| T20 | Error as an outcome; `danger fn`, `ErrorCode`, `return error`, `on error`; checked numeric conversions | Functions, `label`, type ranges | `#errors #contracts #conversion` |
| T21 | Project, manifest; `Skadi.toml`; CLI `new/check/build/run` | Single file and working directory | `#projects #manifest #cli` |
| T22 | Program arguments, directory; `args`, `fs.list`, `fs.join`, `fs.is_dir` | `Path`, `Text List`, traversal | `#filesystem #arguments #paths` |
| T23 | Resource owner, borrowing, ownership transfer, closing; `File`, `view/edit/move`, `fs.open`, `close` | File I/O, `on error`, lifetime | `#resources #ownership #files` |
| T24 | Module, export, direct dependency; `import`, `local`, `hide`, local packages | Decomposition and projects | `#modules #dependencies #visibility` |
| T25 | Analysis, debugging, breakpoint; CLI `format/analyze/debug/tui` | Reading diagnostics and checking behavior | `#tooling #debugging #diagnostics` |
| T26 | Measurement units and applied math; `Time/Duration/ByteSize/Angle`, vectors | Arithmetic, precision, choosing types | `#math #units #vectors` |
| T27 | Bit, mask, shift; `bit*` family | Fixed-width numbers and state models | `#bits #numeric-width` |
| T28 | Region, placement, clearing; `Memory`, `place in`, `clear`, experimental `allow grow/drop` | Lifetime and memory budgets | `#memory #regions #resources` |
| T29 | Task, channel, cooperative cancellation, bounded waits; `Task/Channel`, `run/wait` | Ownership, errors, intervals | `#concurrency #channels #cancellation` |
| T30 | Framebuffer, coordinate, color, shape; `Canvas`, `checksum` | Math and data models | `#canvas #graphics #coordinates` |
| T31 | Window, frame, input snapshot; `Window`, `Input`, `Key` | Canvas, resources, responsive loops | `#window #input #frames` |
| T32 | ABI, native adapter; `external fn/struct/danger fn`, `[native]` | Explicit contracts, fixed-width types, builds | `#ffi #native #abi` |
| T33 | Capstone requirements and reading contracts | Modules, dependencies, errors | `#capstone #architecture` |
| T34 | Predictable demo data source | Checking calculations and data history | `#capstone #testing #data-model` |
| T35 | OS metrics source | C adapter, errors, data contracts | `#capstone #metrics #ffi` |
| T36 | Complete sampling and shutdown cycle | Time, history, `Task/Channel`, responsiveness | `#capstone #sampling #concurrency` |
| T37 | User-facing capstone mode | Canvas, window, console, platform boundaries | `#capstone #visualization #ux` |
| T38 | Project readiness checks | Builds, validation, counterexamples, explaining architecture | `#capstone #validation` |
| G01 | Game loop, collision, score | Canvas, Input, states, coordinates | `#game #canvas #input` |
| E01 | Firmware, target, SDK; `embedded prepare` | Builds, configuration, `doctor` | `#embedded #targets #setup` |
| E02 | GPIO, interrupt, flashing, serial monitor; `on interrupt` | Channels, resources, experimental ESP32 backend | `#embedded #interrupts #hardware` |

The map records teaching order; it does not promise to cover an entire API
in one lesson. Check the reference before writing each chapter.
