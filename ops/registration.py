"""Single-purpose Unix socket relay; systemd supplies socket and credential."""
import http.client
import json
import os
import re
import socket
import socketserver
from http.server import BaseHTTPRequestHandler
from pathlib import Path

HOOK = (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "hook").read_text().strip()
AUTH = (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "auth").read_text().strip()
if not re.fullmatch(r"[a-f0-9]{64}", AUTH):
    raise ValueError("Invalid authentication configuration")
if not re.fullmatch(r"[a-f0-9-]{36}", HOOK):
    raise ValueError("Invalid hook configuration")


class Relay(BaseHTTPRequestHandler):
    timeout = 5

    def log_message(self, format, *args):
        pass

    def do_POST(self):
        if self.path != "/inscripcion" or self.headers.get_content_type() != "application/json":
            return self.send_error(400)
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 4096:
                return self.send_error(413)
            data = json.loads(self.rfile.read(size))
            if not isinstance(data, dict) or set(data) != {"name", "email", "level", "source", "consent"}:
                return self.send_error(400)
            if data["consent"] is not True or data["source"] != "royoquant":
                return self.send_error(400)
            for key in ("name", "email", "level"):
                value = data[key]
                if not isinstance(value, str) or not value.strip() or len(value) > 254 or not value.isprintable():
                    return self.send_error(400)
            if not re.fullmatch(r"[^@\s]+@[^@\s]+\.[^@\s]+", data["email"]):
                return self.send_error(400)
        except (ValueError, RecursionError):
            return self.send_error(400)
        conn = http.client.HTTPConnection("127.0.0.1", 15678, timeout=5)
        try:
            conn.request("POST", "/webhook/" + HOOK, json.dumps(data),
                         {"Content-Type": "application/json", "X-RoyoQuant-Intake": AUTH})
            code = conn.getresponse().status
        except (OSError, http.client.HTTPException):
            code = 502
        finally:
            conn.close()
        self.send_response(204 if 200 <= code < 300 else 502)
        self.end_headers()


# systemd passes an already listening AF_UNIX stream on Linux.
with socketserver.TCPServer(("", 0), Relay, bind_and_activate=False) as server:
    server.socket.close()
    server.socket = socket.socket(fileno=3)
    server.serve_forever()
