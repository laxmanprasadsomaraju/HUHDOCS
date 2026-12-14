// The 17 provider connectors from docs/INTEGRATIONS_SETUP.md / KNOWN_LIMITATIONS.md.
// All are contract-tested against mocks built from each provider's public API reference
// (live_verified: false). They must be labelled honestly until verified with live accounts.
export const INTEGRATION_STATUS = "Built — verification with live accounts in progress";

export type Integration = { name: string; category: string; does: string };

export const INTEGRATIONS: Integration[] = [
  { name: "HubSpot", category: "CRM", does: "Pull contacts (paged), update a contact by email, signed webhooks" },
  { name: "Salesforce", category: "CRM", does: "Pull contacts, update a contact" },
  { name: "Pipedrive", category: "CRM", does: "Pull persons, update a person" },
  { name: "Zoho CRM", category: "CRM", does: "Pull contacts, update a contact" },
  { name: "Google Drive", category: "Storage", does: "Upload signed PDFs" },
  { name: "OneDrive", category: "Storage", does: "Upload signed PDFs (Microsoft Graph)" },
  { name: "SharePoint", category: "Storage", does: "Upload signed PDFs (Microsoft Graph)" },
  { name: "Dropbox", category: "Storage", does: "Upload signed PDFs, webhooks" },
  { name: "Slack", category: "Messaging", does: "Post messages, signed events" },
  { name: "Microsoft Teams", category: "Messaging", does: "Adaptive-card notifications via a workflow or incoming webhook" },
  { name: "QuickBooks Online", category: "Accounting", does: "Draft invoice from an approved quote" },
  { name: "Xero", category: "Accounting", does: "Draft invoice from an approved quote" },
  { name: "BambooHR", category: "HR", does: "Import employees as contacts" },
  { name: "Stripe", category: "Payments", does: "Checkout and signed payment webhooks" },
  { name: "PayPal", category: "Payments", does: "Orders with idempotent request IDs" },
  { name: "Twilio SMS", category: "Signer verification", does: "SMS one-time passcodes for signers" },
  { name: "Stripe Identity", category: "Signer verification", does: "ID document check for signers" },
];

export const CATEGORY_ORDER = ["CRM", "Accounting", "Storage", "Messaging", "Payments", "Signer verification", "HR"];
