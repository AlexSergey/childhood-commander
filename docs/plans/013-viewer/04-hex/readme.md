# 013/04 — Hex

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui,
docs

Any file as its bytes: offsets, sixteen bytes a row and their characters, with search by bytes or by text, a place gone
to by its offset, and copy. It is what F3 shows for a file we know nothing better for. The design:
[`../00-design.md`](../00-design.md), Goals 1 and 3, "`commander-content`" (`hex_rows`, `Finder::bytes`), "The core"
(`HexBody`); agent's call 4.

**Depends on:** 03, whose sliding rows, search, go to, selection and copy it uses.

## Steps

| #   | Step               | Status      | Consumes       |
| --- | ------------------ | ----------- | -------------- |
| 01  | [Hex](./01-hex.md) | ✔️ done     | 03/01 to 03/04 |

What holds in every step of [`../03-text`](../03-text/readme.md) holds here.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
