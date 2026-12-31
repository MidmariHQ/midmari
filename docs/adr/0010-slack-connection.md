# 0010: The app connects to Slack through the browser, without a secret in the app

## Status

accepted

## Decision

The app connects with OAuth and PKCE, a proof for apps that cannot hide a secret. Slack sends the browser back to `localhost`. The ID of the Slack app is a value of the build.

## Why

An app on a computer cannot keep a client secret, because anyone can read the file. PKCE replaces it with a random word for each connection. A person sees the page of Slack itself, with the rights that the app asks for, and never copies a token by hand.

A return address with a scheme of its own always gives tokens that end after some hours. For `localhost`, the documents of Slack do not say whether they end. The app takes both: a token that ends comes with a second one, and the app gets the next token with it, without a secret.

## Cost

- Port 47391 is part of the settings of the Slack app, so the app cannot connect while another app uses it.
- The Slack app works in the workspace where it was made. Other workspaces need a review by Slack.
- PKCE cannot be turned off again for a Slack app.

## Where

- [Slack](../slack.md)
- `crates/adapters/src/slack/login.rs`
