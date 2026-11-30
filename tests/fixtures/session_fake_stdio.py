#!/usr/bin/env python3
"""Session-tracking fake MCP server (2025-11-25 legacy revision).

Extends fake_legacy_stdio.py with a persistent process identity: every
tools/call response reports the server's PID. Two CLI invocations that
route through the same warm daemon (or the same stdio subprocess) see the
same PID; two cold CLI invocations each spawn a fresh server and see
different PIDs. Used by the daemon e2e tests to prove connection reuse.
"""
import os
import json
import sys

PID = os.getpid()


def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def ok(mid, payload):
    send({"jsonrpc": "2.0", "id": mid, "result": payload})


def err(mid, code, message):
    send({"jsonrpc": "2.0", "id": mid, "error": {"code": code, "message": message}})


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    method = msg.get("method")
    mid = msg.get("id")
    params = msg.get("params") or {}

    if mid is None:
        continue

    if method == "initialize":
        ok(
            mid,
            {
                "protocolVersion": "2025-11-25",
                "capabilities": {"tools": {}, "logging": {}},
                "serverInfo": {"name": "session-fixture-server", "version": "1.0.0"},
            },
        )
    elif method == "tools/list":
        ok(
            mid,
            {
                "tools": [
                    {
                        "name": "whoami",
                        "description": "Report this server process's PID",
                        "inputSchema": {
                            "type": "object",
                            "properties": {},
                        },
                    }
                ]
            },
        )
    elif method == "resources/list":
        ok(mid, {"resources": []})
    elif method == "prompts/list":
        ok(mid, {"prompts": []})
    elif method == "tools/call":
        ok(
            mid,
            {
                "content": [
                    {"type": "text", "text": "server-pid: {}".format(PID)}
                ]
            },
        )
    elif method == "ping":
        ok(mid, {})
    elif method == "logging/setLevel":
        ok(mid, {})
    else:
        err(mid, -32601, "method not found: " + str(method))
