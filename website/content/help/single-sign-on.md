---
title: Set up single sign-on (OIDC or SAML)
summary: Connect your identity provider and enforce SSO for your domains.
category: Security
order: 10
---
## Before you start

Single sign-on is on the Business plan. You need admin access to your identity provider (for example Microsoft Entra ID, Okta or Google Workspace).

## Configure the identity provider

1. Open **Settings → Single sign-on** and choose **OpenID Connect** or **SAML 2.0**.
2. For OIDC, enter the issuer URL, client ID and client secret, and register the redirect URI shown on the page with your identity provider. For SAML, follow the fields shown for your provider’s metadata.
3. List the **email domains** that should use SSO.
4. Optionally create accounts automatically on first sign-in, with a default role.
5. Save.

## Enforce it

Turn on **Require SSO for these domains** when you are ready. Owners keep their password and MFA as a break-glass route. In **Security policy** you can also require MFA for password sign-in, set the session length and add an IP allow-list.

> SSO has been tested against local test identity providers. Verification with Entra ID, Okta and Google is in progress; if something does not behave as expected, contact us.
