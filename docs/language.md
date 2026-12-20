# Lambda 0.9.2 syntax

Lambda uses Rust 2024 syntax with the following layout grammar. Rust productions refer to their standard meaning. Rust decides type checking, borrow checking, valid documentation positions and macro expansion.

```ebnf
file         = { attribute | item | NL } ;
item         = RustItem | declaration, end | itemHead, body ;
declaration  = use | fileModule | unitStruct | tupleStruct | typeAlias
             | constant | static | associatedDeclaration | foreignDeclaration ;
itemHead     = functionSignature | moduleHead | traitHead | implHead
             | structHead | enumHead | unionHead | externHead ;
body         = RustBracedBody | [":"], NL, INDENT, content, DEDENT ;
content      = items | fields | variants | arms | statements ;
items        = (attribute | item), { attribute | item } ;
fields       = RustField, { ",", RustField }, [","] ;
variants     = RustVariant, { ",", RustVariant }, [","] ;
arms         = arm, { arm } ;
arm          = RustPattern, [guard], "=>", (expression, [","], NL | body) ;
statements   = statement, { statement }, [tail] | tail ;
statement    = item | RustLet, end | expression, end ;
tail         = expression, NL ;
end          = [";"], NL ;
expression   = RustExpression | blockHead, body | conditional
             | bindingPrefix, initializer ;
initializer  = expression | body ;
conditional  = ifHead, body, { elseIfHead, body }, [ "else", body ] ;
blockHead    = closureHead | loopHead | matchHead | label
             | "const" | "unsafe" | "async", ["move"] ;
bindingPrefix = RustLetPattern, "=" | RustAssignmentTarget, "=" ;
```

The enclosing header selects the content production. A bodyless function declaration belongs in a trait or foreign block. Use `{}` for an empty definition. In a let-else statement, the final `else` introduces a body. Executable braces and indented bodies can contain one another at any depth. Field and variant commas follow Rust rules.

NL is a logical line ending, including EOF. Blank and comment-only lines do not change layout. Balanced token trees, multiline literals, method chains, trailing binary operators, conditional chains, generic parameters and where predicates can span physical lines. Use spaces for layout. After completing a header, a following brace opens its explicit body. Otherwise a greater column opens an implicit body. Returning to an enclosing column closes bodies. An else may align with its if or at a consistent column strictly between the header and body.

A final expression without a semicolon is a tail. Add a semicolon to discard its value. Declarations and let bindings always terminate, including after an indented initializer. Match arms receive commas. Explicit statement semicolons and legacy header colons remain valid.

## Delimiters and initializers

Parentheses group expressions, tuples and arguments. Brackets delimit arrays, slices and indexing. These groups suppress ordinary statement separation while allowing executable blocks inside them. Structural braces in imports, patterns and record construction retain Rust separators. Attributes and macro token trees keep their explicit grammar.

In executable braces the same logical newline and tail rules apply as in an indented body. Resolve a complete header before selecting its body, including conditional chains, method calls and multiline iterator expressions. A dot belonging to a decimal literal such as `1.` ends the literal. A separate member access dot can continue a receiver across lines. Range operators remain distinct tokens.

After `=`, collect continuations before counting statements. One expression, including its nested bodies and attached else clauses, supplies the initializer directly. Its final semicolon terminates the enclosing assignment. A leading declaration or multiple statements at the initializer column introduce an implicit block. Its final expression supplies its value. A semicolon inside that block discards the final value. Explicit initializer braces retain the same distinction.

```rust
let a =
    42;             // a is 42
let b =
    let x = a
    x + 1           // b is 43
let c = {
    b + 1;          // c is ()
}
```

## Comments

| Lambda | Rust |
|---|---|
| `++` | `//` |
| `++- … -++` | `/* … */` |
| `-+` | `///` |
| `-++ … ++-` | `/** … */` |
| `+-` | `//!` |
| `+-+ … +-+` | `/*! … */` |

Documentation starts after optional indentation. Ordinary block comments nest. Rust comments and legacy `--` and `{- … -}` comments remain available. Separate adjacent minus signs in subtraction and put a space between an opening brace and unary minus. Rust comment delimiters in translated comment text may need separating spaces. Use Rust comments inside macro trees.

See [blocks](../examples/blocks.lm) and the [conformance suite](../tests/conformance.rs). The resolver recognizes common Rust headers and continuations. Use explicit Rust grouping for ambiguous operator breaks or complex generic bounds. There is no pipeline extension.
