---
title: Connect Claude with the MCP server
summary: Create an API key and add Wigmore Doc to Claude Desktop.
category: AI & MCP
order: 9
---
## Create an API key

Open **Developer Centre**, name a key (for example “Claude MCP”), choose its access level and create it. Copy the key when it is shown. The key acts with your role and organisation, so Claude can do only what you can do.

## Add Wigmore Doc to Claude Desktop

Add an entry like this to Claude Desktop’s MCP configuration, replacing the path, API address and key:

```
{ "mcpServers": { "wigmore-doc": {
    "command": "node",
    "args": ["/path/to/mcp-server/index.mjs"],
    "env": { "WIGMORE_API_URL": "https://your-api-address",
             "WIGMORE_API_KEY": "wd_live_..." } } } }
```

Restart Claude Desktop. Wigmore Doc’s tools appear in Claude.

## What Claude will ask before doing

Tools that send, remind, approve or delete need explicit confirmation, so Claude asks you first. Prices are always calculated by the quote engine, and every call is recorded in the audit trail against the API key. Revoke the key in Developer Centre at any time.
