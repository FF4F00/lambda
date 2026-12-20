# Lambda 0.9.1 syntax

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
             | bindingPrefix, (body | blockHead, body | conditional) ;
conditional  = ifHead, body, { elseIfHead, body }, [ "else", body ] ;
blockHead    = closureHead | loopHead | matchHead | label
             | "const" | "unsafe" | "async", ["move"] ;
bindingPrefix = RustLetPattern, "=" | RustAssignmentTarget, "=" ;
```

The enclosing header selects the content production. A bodyless function declaration belongs in a trait or foreign block. Use `{}` for an empty definition. In a let-else statement, the final `else` introduces a body. Explicit braces, parentheses, brackets, attributes and macro trees retain Rust punctuation internally. Field and variant commas follow Rust rules.

NL is a logical line ending, including EOF. Blank and comment-only lines do not change layout. Balanced token trees, multiline literals, method chains, trailing binary operators, conditional chains, generic parameters and where predicates can span physical lines. Use spaces for layout. A greater column after a header opens a body. Returning to an enclosing column closes bodies. An else may align with its if or at a consistent column strictly between the header and body.

A final expression without a semicolon is a tail. Add a semicolon to discard its value. Declarations and let bindings always terminate, including after an indented initializer. Match arms receive commas. Explicit statement semicolons and legacy header colons remain valid.

| Lambda | Rust |
|---|---|
| `++` | `//` |
| `++- … -++` | `/* … */` |
| `-+` | `///` |
| `-++ … ++-` | `/** … */` |
| `+-` | `//!` |
| `+-+ … +-+` | `/*! … */` |

Documentation starts after optional indentation. Ordinary block comments nest. Rust comments and legacy `--` and `{- … -}` comments remain available. Separate adjacent minus signs in subtraction and put a space between an opening brace and unary minus. Rust comment delimiters in translated comment text may need separating spaces. Use Rust comments inside macro trees.

See [blocks](../examples/blocks.lm) and the [conformance suite](../tests/conformance.rs). The resolver recognizes common Rust headers and continuations. For ambiguous operator breaks, complex generic bounds or nested syntax inside an explicit token tree, use Rust delimiters and punctuation. There is no pipeline extension.
