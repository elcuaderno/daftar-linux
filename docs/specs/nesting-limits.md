# Nesting limits: what a note may nest

A note, a base and a settings file of a vault can come from anyone who can write to its repository. The small parsers of the apps read what is nested by recursion, and so does the evaluation of what they read. A stack that overflows is not an error a program can catch: it ends the app, and it ends it again at each start, since the vault is read then. So each of these parsers has a limit, far past what a person writes, and reads the text past it as text it does not understand.

## The limits

| What is read | One in another, at most | Links of a chain, at most | Past the limit |
| --- | --- | --- | --- |
| An expression of a base (`a && b`, `a.b()`, `f(x)`) | 64 | 200 | the expression is a problem of the base |
| A `filter by function` or `group by function` expression | 64 | 200 | the line is not understood, and is listed above the result |
| The brackets and `NOT` of a filter line, and its `AND`, `OR` and `XOR` | 64 | 200 | the line is not understood, and is listed above the result |
| YAML: lists and maps, block or flow | 64 | no limit | the value too deep is null, and what follows it is read |
| The JSON the desktop apps edit (`OrderedJson`: the icons) | 64 | no limit | the file is not JSON, and is not written |

A chain counts as nesting too, since `a && b && c` is read as `(a && b) && c`. The links are counted over the whole expression or the whole filter line, those in brackets with the rest. A list or a map that is long and not deep has no limit.

## The tests every app must have

1. An expression of 100,000 `(`, of 100,000 `!`, of 100,000 `&&`, of 100,000 `? :` and of 100,000 method calls is refused, and none of them ends the program. A test may take 20,000 where the platform is slower.
2. An expression with 200 `&&` and one with 60 brackets are read.
3. A filter line of as many brackets, `NOT (` or `OR` is listed as not understood; one with 60 brackets and one with 200 `OR` are read.
4. A YAML value of as many `[`, of as many `- ` on one line and a staircase of 2,000 keys is read with at most 64 levels under the first, and a key after the staircase is still read.
5. JSON with 64 arrays one in another is read, and with 65 it is refused (the desktop apps).
