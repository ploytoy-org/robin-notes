# Robin Notes

[中文](./README.md) | [English](./README_en.md)

> A quiet robin keeping watch over your local digital garden—lightweight, open-source, local-first Markdown notes.

## 🌿 Introduction

**Robin Notes** is an open-source, cross-platform, local-first Markdown note-taking app built entirely with **Rust** and **NSH**.

Like the European robin—the gardener's quiet companion and a resident bird that never abandons its own courtyard—your notes stay **offline as plain Markdown files** in your own folders, free from proprietary databases and cloud lock-in.

**Supported Platforms**: `Windows`, `macOS`, `Linux`, `Android`, `iOS`, `Web`.

## ✨ Philosophy

- **Gardener's Friend** — A calm, nimble companion as you tend your personal digital garden
- **Resident Bird** — Plain local filesystem storage, zero proprietary databases, complete data sovereignty
- **Fast & Focused** — Crisp, distraction-free writing across folders you own
- **All-Rust Cross-Platform** — Shared Rust core and native UI across desktop, mobile, and web

## 📝 License

[Mozilla Public License 2.0](https://github.com/ploytoy-org/robin-notes/blob/main/LICENSE)

## 🌈 Markdown Demo

### Text Formatting

This tests **bold**, *italic*, ~~strikethrough~~, and `inline code`.

**Combined *formatting* with `code` inside.**

==highlight==

### Headers

# H1
## H2
### H3
#### H4
##### H5
###### H6

### Code Blocks

#### Inline

Use `console.log('Hello')` for debugging.

#### Block

```rust
fn hello() -> &'static str {
    "Hello Robin Notes!"
}
```

### Blockquotes

> This is a blockquote.
>> Nested blockquote.

### Links

[GitHub](https://github.com/ploytoy-org/robin-notes)

[Link with title](https://github.com/ploytoy-org/robin-notes "Robin Notes")

### Lists

#### Unordered

- Item 1
- Item 2
    - Nested item 2.1
    - Nested item 2.2
        - Nested item 2.2.1
        - Nested item 2.2.2

#### Ordered

1. First item
2. Second item
    1. Nested ordered 2.1
    2. Nested ordered 2.2

### Task Lists

- [x] Completed task
    - [x] Nested completed task
- [ ] Incomplete task
    - [ ] Nested incomplete task

### Image

![Image](assets/images/icon.png)

### Tables

| Name | Age | City |
| --- | --- | --- |
| Alice | 24 | London |
| Bob | 29 | Paris |

### Horizontal Rule

---
