Follow docs/implementation.md in order. Forbid unsafe. Run scripts/check before tagging. Keep transformations pure and never overwrite native files.

Commit and push requested project changes to origin after verification unless the user explicitly says otherwise. This overrides the local-only push guidance in docs/implementation.md. Leave unrelated changes out of the commit.

For each commit that Codex helps create, include the following trailer after a blank line at the end of the commit message.

```text
Co-authored-by: Codex <codex@openai.com>
```
