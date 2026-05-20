# mcp-postgres-server

A lightweight [Model Context Protocol (MCP)](https://modelcontextprotocol.io) server written in Rust that gives AI assistants (e.g. Claude) read-only access to a PostgreSQL database.

## What it does

The server speaks the MCP stdio transport — it reads JSON-RPC messages from stdin and writes responses to stdout. It exposes three tools:

| Tool | Description |
|---|---|
| `list_schema` | Returns all tables and columns in the `public` schema |
| `run_query` | Executes a read-only `SELECT` query and returns rows as JSON |
| `get_procedure` | Fetches the full source code and signature of a stored procedure or function |

`run_query` enforces safety at two levels: it rejects anything that doesn't start with `SELECT`, and wraps every query in a `BEGIN READ ONLY` transaction so Postgres itself prevents mutations.

`get_procedure` accepts a `name` (required) and an optional `schema` (defaults to `public`). Example RPC call:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_procedure","arguments":{"schema":"account","name":"list_users"}}}
```

## Requirements

- Rust (edition 2024)
- A running PostgreSQL instance

## Setup

1. Clone the repo and create a `.env` file in the project root:

   ```
   DATABASE_URL=postgres://user:password@localhost/dbname
   ```

2. Build the server:

   ```sh
   cargo build --release
   ```

   The binary is produced at `target/release/mcp-postgres-server`.

## Usage with Claude Desktop

Add the server to your Claude Desktop config (`~/Library/Application Support/Claude/claude_desktop_config.json` on macOS):

```json
{
  "mcpServers": {
    "postgres": {
      "command": "/path/to/mcp-postgres-server",
      "env": {
        "DATABASE_URL": "postgres://user:password@localhost/dbname"
      }
    }
  }
}
```

Restart Claude Desktop. Claude will now be able to call `list_schema`, `run_query`, and `get_procedure` against your database.

## Usage with Claude Code

```sh
claude mcp add postgres /path/to/mcp-postgres-server
```

Or add it manually to `.claude/settings.json`:

```json
{
  "mcpServers": {
    "postgres": {
      "command": "/path/to/mcp-postgres-server",
      "env": {
        "DATABASE_URL": "postgres://user:password@localhost/dbname"
      }
    }
  }
}
```

## Debugging

MCP servers communicate over stdio, so stderr is the only place to surface logs without corrupting the JSON-RPC stream. Redirect stderr to a file and tail it in a separate terminal:

```json
{
  "mcpServers": {
    "postgres-mcp": {
      "command": "/bin/sh",
      "args": [
        "-c",
        "/path/to/mcp-postgres-server 2>>/tmp/mcp-db-server.log"
      ],
      "env": {
        "DATABASE_URL": "postgres://user:password@localhost:5432/dbname"
      }
    }
  }
}
```

Then in a terminal:

```sh
tail -f /tmp/mcp-db-server.log
```

The `>>` appends across restarts so you don't lose earlier output. The log file is created automatically on first run.

## Project structure

```
src/
  main.rs       — stdio event loop (reads lines, writes responses)
  protocol.rs   — JSON-RPC request/response types
  handler.rs    — method routing (initialize, tools/list, tools/call)
  tools.rs      — SQL logic (list_schema, run_query, get_procedure)
  db.rs         — connection pool setup
```

## Dependencies

| Crate | Purpose |
|---|---|
| `tokio` | Async runtime |
| `serde` / `serde_json` | JSON serialization |
| `sqlx` | Async PostgreSQL driver |
| `dotenvy` | `.env` file loading |
| `anyhow` | Error handling |
