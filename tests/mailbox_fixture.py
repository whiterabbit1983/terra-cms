"""Disposable loopback SMTP sink; never forwards mail."""
import queue
import re
import socketserver
import threading
from email import policy
from email.parser import BytesParser


class Sink(socketserver.StreamRequestHandler):
    def handle(self):
        self.wfile.write(b"220 localhost ESMTP\r\n")
        while line := self.rfile.readline():
            if line.startswith(b"QUIT"):
                self.wfile.write(b"221 bye\r\n")
                break
            if line.startswith(b"MAIL") and getattr(self.server, "reject", False):
                self.wfile.write(b"451 Try later\r\n")
                continue
            if line.startswith(b"DATA"):
                self.wfile.write(b"354 go\r\n")
                chunks = []
                while part := self.rfile.readline():
                    if part == b".\r\n":
                        break
                    chunks.append(part)
                message = BytesParser(policy=policy.default).parsebytes(b"".join(chunks))
                self.server.messages.put((str(message["To"]), message.get_content()))
            self.wfile.write(b"250 localhost\r\n")


def start(env):
    server = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Sink)
    server.daemon_threads = True
    server.messages = queue.Queue()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for name in list(env):
        if name.startswith("TERRA_SMTP_"):
            del env[name]
    env.update(TERRA_SMTP_HOST="127.0.0.1", TERRA_SMTP_PORT=str(server.server_address[1]),
               TERRA_SMTP_FROM="sender@example.test")
    return server


def code(server, recipient):
    address, text = server.messages.get(timeout=5)
    assert address == recipient
    return re.search(r"Code: ([0-9a-f]{32})", text)[1]
