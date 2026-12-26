# Local activities and widgets

Use a local activity for one job with a known lifetime. Use a widget for a reusable status or progress card in Control Center. Run the daemon and `dynais-ctl` from the same build and Linux user session.

## Show an activity

```sh
job=$(dynais-ctl activity create --title "Copying photos" --icon transfer \
      --subtitle "10 of 50" --progress 20 --color '#38BDF8' --ttl 300)
dynais-ctl activity update "$job" --subtitle "35 of 50" --progress 70
dynais-ctl activity list
dynais-ctl activity finish "$job" --title "Copied" --subtitle "50 of 50" --progress 100
```

`create` prints an ID. Keep it to update the card. Each update preserves omitted fields and renews the lifetime. Pass `--progress none` to clear the bar. `finish` revokes the update key and keeps the final card for five seconds. For immediate removal of an active card use `dynais-ctl activity remove "$job"`. `list` prints the IDs as JSON.

- The default lifetime is 300 seconds. `--ttl` accepts 1 through 3600. Hidden activities expire on the next access. Activities end with the daemon session.
- A maximum of 16 activities may coexist. Allow at most four changes per ID and 20 activity requests in total per second. The CLI exits unsuccessfully on rejected requests.
- An activity key lives in a private mode `0600` runtime file. The CLI reads it automatically. Processes running under your user ID share that trust boundary. Keep secrets out of activity text and command arguments.

## Inspect and approve a widget

1. Open **Settings → Widgets**. Enter `owner/repo` or paste a public GitHub repository URL. The repository must contain a regular `widget.json` at the root of its default branch.
2. Select **Preview** or press Enter. DynaIS resolves the current commit, reads the manifest from that immutable tree and computes SHA-256 locally. Preview contacts GitHub only. Check the publisher, version, target, interval, fields and whether a token will be sent. Approval is bound to the reviewed bytes, even if the branch moves. Verify the publisher separately.
3. Choose **Approve** to install the reviewed manifest. Open **Widgets** next to the page buttons at the bottom of Control Center while at least one installed widget is enabled, or use `dynais-ctl open widgets`. Up to 16 widgets can be installed.
4. To update, preview and approve a newer semantic version from the same repository. Each update clears the old token. To stop requests, disable the widget. To remove its records and token, confirm **Remove**.

In a terminal, `dynais-ctl widget inspect OWNER/REPO` previews the default branch. You can also paste a GitHub repository URL such as `https://github.com/OWNER/REPO` in place of `OWNER/REPO` for inspection, installation or updates. Use `dynais-ctl widget install OWNER/REPO` or `dynais-ctl widget update OWNER/REPO` to review the permissions and approve once at the prompt. Press Enter to cancel. This shortcut requires interactive input and output.

For scripts use `dynais-ctl widget inspect OWNER/REPO COMMIT_OR_TAG`. Review the output and use the resolved commit SHA for `install` or `update`. Supply each approval flag once, in any order after the commit SHA. For example, after publishing the [sample manifest](../examples/widget.json) unchanged, replace `OWNER/REPO` and `FULL_COMMIT_SHA` with the values you inspected.

```sh
dynais-ctl widget install OWNER/REPO FULL_COMMIT_SHA \
  --version 1.0.0 \
  --sha256 822d318fc674a2f4bdaaa5e43d9a7b1c9c157ef51b3faf9e6f56ccb6370cbc45 \
  --allow-domain ipc:build --allow-fields '$.job,$.stage,$.branch,$.percent'
dynais-ctl widget list
dynais-ctl open widgets
printf '%s\n' '{"job":"Linux build","stage":"Testing","branch":"main","percent":73}' |
  dynais-ctl widget feed build-progress build
```

The feed requires the installed, enabled widget ID and the exact approved feed name. Send one compact UTF-8 JSON line of up to 3500 bytes on standard input. A feed uses local IPC and never schedules a network request. Manage an installation with `dynais-ctl widget disable ID`, `enable ID` or `remove ID`. Use `dynais-ctl widget help` for the full command forms.

## Write a manifest

Validate a local file with `dynais-ctl widget check examples/widget.json`. This reads only the specified file and displays the requested permissions. To distribute it, publish a regular, non-executable `widget.json` at the root of a public GitHub repository. The digest covers the original bytes, including line endings. The loader reads GitHub metadata and the single manifest blob. It does not clone repositories, unpack archives or load external QML, scripts, binaries or icons.

An HTTPS example reads public repository information.

```json
{
  "schema": 1,
  "id": "hello-world",
  "name": "Repository status",
  "version": "1.0.0",
  "source": {
    "kind": "https",
    "url": "https://api.github.com/repos/octocat/Hello-World",
    "refresh_seconds": 300
  },
  "view": {
    "template": "status",
    "icon": "server",
    "color": "#38BDF8",
    "title": "$.full_name",
    "subtitle": "$.visibility",
    "badge": "$.stargazers_count"
  }
}
```

| Field | Rules |
| --- | --- |
| Manifest | One UTF-8 JSON object up to 32 KiB, schema 1. Unknown fields and repeated manifest keys are rejected. |
| `id` and `feed` | Start with a lowercase ASCII letter, then use lowercase ASCII letters, digits or hyphens. Maximum 48 characters. System identifiers are reserved. |
| `name` and `version` | A plain name of up to 64 characters and a semantic version up to 48 bytes. |
| `source` | Either `{"kind":"ipc","feed":"build"}` or one fixed HTTPS URL with `refresh_seconds` from 30 to 86400 and optional `auth` set to `none` or `bearer`. |
| `view` | Choose `status` or `progress`. Supply `#RRGGBB` and a built-in icon. Available icons are `server`, `clock`, `transfer`, `music`, `widgets`, `bt-computer` and `wifi`. |
| Field paths | Start with `$` and add up to eight dot keys or array indices, for example `$.jobs[0].name`. Use ASCII letters, digits, underscores or hyphens in keys. Indices run from 0 to 63. Limit paths to 128 bytes. |
| Display values | `title` is required, up to 80 characters. Optional `subtitle` and `badge` allow 160 and 24 characters. Use plain strings. Badges also accept numbers. The progress template requires a numeric `progress` between 0 and 100. All mapped fields must exist in each response. |

## Network access and tokens

DynaIS issues GET requests to the approved public HTTPS URL on port 443. Use a lowercase DNS name and a canonical path. Omit query strings, escapes, credentials, explicit ports and fragments. Redirects, compressed bodies, system proxies, IP literals and DNS results containing non-public or IPv4-mapped IPv6 addresses are rejected. Responses must be HTTP 200 JSON up to 128 KiB, with at most 24 levels below the root and 8192 values. Only the validated fields reach the card.

Each request has an eight-second deadline, including response body reads. Only visible, enabled rows request data. Locking the session or hiding the panel stops refreshes and discards late results. A request already sent may still reach its destination. Three requests may run at once, up to two per domain. Repeated errors increase the delay. A stale label marks the last valid value. Opening and closing the panel does not bypass the refresh interval.

If you approve `auth: "bearer"`, the selected server receives the token in its Authorization header. Use a limited token for that service. CLI approval also requires `--allow-bearer`. Supply a token of 8 to 1,024 ASCII characters through a private file or pipe. If the saved token is missing or corrupt, the widget stays listed and asks for a replacement before making another request.

```sh
dynais-ctl widget secret ID < /path/to/private-token
dynais-ctl widget clear-secret ID
```

The widget directory is `$XDG_DATA_HOME/dynais/widgets/<id>/`, normally `~/.local/share/dynais/widgets/<id>/`. DynaIS uses mode `0700` directories and `0600` files. The installation and approval are in `install.json`. The optional `secret.json` contains the token in plaintext. These files stay on this machine and are excluded from DynaIS settings backups. Protect them from other programs running as your user. Widget approvals are independent of the signed application updater.
