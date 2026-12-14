---
title: Import your data from PandaDoc
summary: Preview, map, import and resume a PandaDoc migration.
category: Migration
order: 8
---
## Before you start

Gather a PandaDoc export of your contacts, products, templates and documents in the shape of PandaDoc’s public API list responses. For completed documents you want to archive, include the signed PDF.

## Run the migration

1. Open **Integrations** and choose **PandaDoc migration**.
2. Paste or upload your export.
3. Optionally change the **field mapping**, for example to read a phone number from a custom field.
4. Choose **Preview import**. The preview writes nothing: it shows what would be created, skipped as a duplicate, or rejected, and why.
5. When the preview looks right, run the import.

## Duplicates and resuming

Contacts are matched by email, products by SKU, templates by name and documents by PandaDoc ID, so running the same import twice does not create duplicates. If items fail, fix the data and resume the run; only pending and failed items are retried.

## What to check afterwards

- Templates arrive as text: PandaDoc’s API does not expose their layout, so rebuild the design in the editor.
- Products arrive as one-time charges; mark recurring items.
- Signed PDFs are stored unchanged with their SHA-256 hash. The original signature evidence remains PandaDoc’s.
