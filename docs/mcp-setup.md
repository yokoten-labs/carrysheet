# Connect an AI client to Carrysheet

> **Not tested yet.** These settings come from each client's own docs, read on 2026-12-22.
> We have not tried them with Carrysheet. We call a client supported only after a real tool call worked in it.

The client starts `carrysheet-cli` for you, and talks to it over MCP (Model Context Protocol). You tell the client two full paths:

1. **The program**, for example `/Users/<user>/bin/carrysheet-cli`. [Install it](../README.md#install) first.
2. **The folder with your workbooks**, for example `/Users/<user>/Documents/books`. This is `--root`.

Replace both example paths below with your own. If a settings file already has content, add only the `carrysheet` entry.
In the names of settings files and logs, `~` means your home folder.

## Rules for the paths

- **Always give `--root`.** The server can use only files inside that folder. Without `--root`, it uses the folder that the client starts it in. That can be your home folder or a whole drive, and then the server refuses to start.
- **Write the full path.** A relative path depends on where the client starts the server.
- **Do not write `~`.** A terminal turns `~` into your home folder, but Carrysheet does not. From a settings file, it looks for a folder named `~`, and stops with `cannot be used`.
- **In a JSON file on Windows, write each `\` twice**: `"C:\\Users\\<user>\\Documents\\books"`. The program's name ends in `.exe`. In a terminal, write each `\` once.
- **To protect your files, add `--read-only`** as the last argument (in JSON: `, "--read-only"`). The client then gets only `overview` and `read`, which never change a file.

## Claude Code

Run this in a terminal. `--scope user` makes the server available in all your projects ([Claude Code docs](https://code.claude.com/docs/en/mcp)).

```sh
claude mcp add --scope user carrysheet -- /Users/<user>/bin/carrysheet-cli mcp serve --root /Users/<user>/Documents/books
```

## Claude Desktop

Open **Settings > Developer > Edit Config**. This opens `claude_desktop_config.json` ([Claude Desktop guide](https://modelcontextprotocol.io/docs/2026-07-28/develop/connect-local-servers)). Save it, then quit Claude Desktop completely and start it again.

```json
{
  "mcpServers": {
    "carrysheet": {
      "command": "/Users/<user>/bin/carrysheet-cli",
      "args": ["mcp", "serve", "--root", "/Users/<user>/Documents/books"]
    }
  }
}
```

## Codex CLI

Add this to `~/.codex/config.toml` ([Codex docs](https://learn.chatgpt.com/docs/extend/mcp.md?surface=cli)). This file is TOML, not JSON: in single quotes, write each `\` once.

```toml
[mcp_servers.carrysheet]
command = '/Users/<user>/bin/carrysheet-cli'
args = ['mcp', 'serve', '--root', '/Users/<user>/Documents/books']
```

## Cursor (now named Grok Build)

Add this to `~/.cursor/mcp.json` ([Grok Build docs](https://docs.grok.com/build/agents-window/mcp)).

```json
{
  "mcpServers": {
    "carrysheet": {
      "type": "stdio",
      "command": "/Users/<user>/bin/carrysheet-cli",
      "args": ["mcp", "serve", "--root", "/Users/<user>/Documents/books"]
    }
  }
}
```

## VS Code Copilot

Add this to `~/.copilot/mcp-config.json` ([VS Code docs](https://code.visualstudio.com/docs/agents/reference/mcp-configuration)). Select **Copilot** as the session target in the chat. The older `.vscode/mcp.json` file uses another format, which VS Code calls deprecated.

```json
{
  "mcpServers": {
    "carrysheet": {
      "type": "stdio",
      "command": "/Users/<user>/bin/carrysheet-cli",
      "args": ["mcp", "serve", "--root", "/Users/<user>/Documents/books"],
      "tools": ["*"]
    }
  }
}
```

## Gemini CLI

Add the same JSON as for Claude Desktop to `~/.gemini/settings.json` ([Gemini CLI docs](https://github.com/google-gemini/gemini-cli/blob/main/docs/tools/mcp-server.md)). Then run `gemini trust` in the folder you work in. In an untrusted folder, the server shows as `Disconnected`. Since June 2026, Gemini CLI needs a paid API key or a company licence.

## If the client shows no tools

1. Run the program in a terminal, with the same full paths: `<program> mcp serve --root <folder>`.
   - It works if one line says `4 tools`, and the program then waits. With `--read-only`, the line says `2 tools (read-only)`. Press Ctrl+C to stop it.
   - If it fails, it prints `error`, `fix` and `why`. An error shows your home folder as `~`, so check the settings file for a real `~`.
2. Check the settings file. A missing comma or a single `\` breaks JSON.
3. Quit the client completely and start it again. Accept its question about trust, if it asks one.
4. Look in the client. Carrysheet keeps no log file: it writes its log to stderr, and the client decides where that goes.

| Client | See the server | See its log |
|---|---|---|
| Claude Code | `/mcp` | Start `claude --debug=mcp`, then read `~/.claude/debug/` |
| Claude Desktop | **+ > Connectors** | `mcp-server-carrysheet.log` in `~/Library/Logs/Claude` (macOS), in `~/.config/Claude/logs` (Linux), or in `Claude\logs` under `%APPDATA%` or `%LOCALAPPDATA%` (Windows) |
| Codex CLI | `/mcp` | Its docs do not say |
| Cursor | **Customize** in the sidebar | Output panel, **MCP Logs** |
| VS Code Copilot | **MCP: List Servers** | The same command, then **Show Output** |
| Gemini CLI | `/mcp list` | Start `gemini --debug`, then press F12 |

Did it work, or not? Please [tell us](https://github.com/yokoten-labs/carrysheet/issues) the client, its version and your system. Remove names and private paths first.
