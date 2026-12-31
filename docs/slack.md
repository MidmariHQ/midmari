# Slack

A routine can set your Slack status while you focus, and pause the notifications of Slack. This page says how the app connects, what it calls, and how to set up the Slack app. The rules are in [Features](features.md#calendars-and-slack), and the choice of the connection is in [decision 0010](adr/0010-slack-connection.md).

## Set up the Slack app

Slack needs to know which app asks. Do this once for your workspace:

1. Open <https://api.slack.com/apps>, choose "Create New App", then "From a manifest", and pick your workspace.
2. Paste this manifest, and create the app:

   ```yaml
   display_information:
     name: Midmari
   oauth_config:
     redirect_urls:
       - http://localhost:47391/slack
     scopes:
       user:
         - users.profile:read
         - users.profile:write
         - dnd:read
         - dnd:write
     pkce_enabled: true
   settings:
     token_rotation_enabled: false
   ```

3. Copy the "Client ID" from "Basic Information". It is not a secret.
4. Build the app with it: `MIDMARI_SLACK_CLIENT_ID=<the ID> make bundle`.
5. Open Settings, then Slack, and press Connect.

A build without the ID says so in Settings, and everything else works.

## Connection

The app opens the Slack page in your browser, and waits up to 5 minutes for the answer on `localhost`, port 47391. Slack sends a code there, and the app exchanges it for a token. The token goes to the secret store of the system.

On an iPhone, the page opens over the app and not in a browser of its own. iOS stops an app that left the screen, and a stopped app cannot take the answer.

## Calls

| Call | Use |
|---|---|
| `users.profile.get` | Reads your status before each change |
| `users.profile.set` | Sets the status with its end, and brings the earlier one back |
| `dnd.info` | Reads whether the notifications pause already |
| `dnd.setSnooze` | Pauses the notifications until the step ends |
| `dnd.endSnooze` | Ends the pause, when the app began it |
| `oauth.v2.access` | Exchanges the code from the browser for a token |

- One thread makes the calls. It waits a second for a newer change, so a quick pause and resume sends nothing.
- The status clears automatically 2 minutes after the step.
- The database holds the earlier status before the first change. After a crash, the next start brings it back.
- When you set another status during the step, the app leaves it alone.

## Failures

| What happens | What the app does |
|---|---|
| Slack does not answer | Tries again after 30 seconds, and says once that the session goes on |
| Slack limits the number of calls | Waits as long as Slack says |
| The token is about to expire | Gets the next one, without asking you |
| Slack refuses the token | Asks you in Settings to connect again |
| You close the browser, or say no | Says so in Settings, and changes nothing |
