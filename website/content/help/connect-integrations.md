---
title: Connect a CRM, accounting or storage app
summary: Connect a provider, map fields and check its logs.
category: Integrations
order: 11
---
## Connect

Open **Integrations**, find the provider and choose **Connect**. For OAuth providers you are sent to the provider to approve access; Wigmore Doc requests the minimum scopes it needs. For key-based providers, paste the key; it is encrypted at rest.

## Map fields

Where a provider’s fields differ from ours (for example a custom phone field in your CRM), set the field mapping for that connection.

## Check what happened

Every call to the provider is logged with its operation, status, attempts, duration and record count. Open the connection’s **Logs** to see them.

## Disconnect

Disconnecting deletes the stored credentials and, where the provider supports it, revokes access at the provider. The result is recorded in the audit trail.

> All provider connectors are built and tested against mocks of each provider’s published API. Verification with live accounts is in progress, so check your first sync carefully.
