#!/usr/bin/env python3
"""A proxy that answers for every site itself, with asobi-testsites' made-up answers, over real HTTPS.

Usage: test-proxy.py folder port-file answer-program [--strangers host,host]

It makes its own certificate authority in the folder (ca.pem). The app must be told to trust it (network.json). Sites named with
--strangers get a certificate from an authority that nobody was told about: the app must refuse those. Used by run-emulator.sh to
check the app's whole network code without contacting a site.
"""
import argparse
import pathlib
import socket
import socketserver
import ssl
import subprocess
import threading
import time

parser = argparse.ArgumentParser()
parser.add_argument("folder", type=pathlib.Path)
parser.add_argument("port_file", type=pathlib.Path)
parser.add_argument("answer")
parser.add_argument("--strangers", default="")
args = parser.parse_args()
args.folder.mkdir(parents=True, exist_ok=True)
strangers = [h for h in args.strangers.split(",") if h]


def openssl(*words):
    subprocess.run(["openssl", *map(str, words)], check=True, capture_output=True)


def authority(name):
    key, cert = args.folder / f"{name}.key", args.folder / f"{name}.pem"
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30", "-subj", f"/CN=Test {name}",
            "-keyout", key, "-out", cert)
    return key, cert


known, unknown = authority("ca"), authority("unknown")
contexts = {}
making = threading.Lock()


def context(host):
    if host not in contexts:
        ca_key, ca = unknown if any(host.endswith(s) for s in strangers) else known
        base = args.folder / f"site-{len(contexts)}"
        key, request, cert, extra = (base.with_suffix(s) for s in (".key", ".csr", ".pem", ".ext"))
        extra.write_text(f"subjectAltName=DNS:{host}\n")
        openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=site", "-keyout", key, "-out", request)
        openssl("x509", "-req", "-in", request, "-CA", ca, "-CAkey", ca_key, "-set_serial", len(contexts) + 10, "-days", "30",
                "-extfile", extra, "-out", cert)
        # The emulator's clock is a moment behind, and a certificate from the future isn't valid.
        time.sleep(3)
        made = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        made.load_cert_chain(cert, key)
        contexts[host] = made
    return contexts[host]


class Handler(socketserver.StreamRequestHandler):
    def head(self, file):
        lines = []
        while (line := file.readline().decode("latin-1").strip()):
            lines.append(line)
        return lines

    def handle(self):
        first = self.head(self.rfile)
        if not first or not first[0].startswith("CONNECT "):
            return
        host = first[0].split()[1].rsplit(":", 1)[0]
        self.wfile.write(b"HTTP/1.1 200 OK\r\n\r\n")
        print("connection", host, flush=True)
        try:
            with making:
                site = context(host)
            with site.wrap_socket(self.connection, server_side=True) as secure, secure.makefile("rwb") as file:
                while head := self.head(file):
                    length = next((int(h.split(":")[1]) for h in head if h.lower().startswith("content-length:")), 0)
                    url = f"https://{host}{head[0].split()[1]}"
                    out = subprocess.run([args.answer, url], input=file.read(length), capture_output=True).stdout
                    kind, _, body = out.partition(b"\n")
                    status = b"200 OK" if out else b"404 Not Found"
                    print("request", status.decode()[:3], url, flush=True)
                    file.write(b"HTTP/1.1 %s\r\nContent-Type: %s\r\nContent-Length: %d\r\n\r\n%s"
                               % (status, kind or b"text/plain", len(body), body))
                    file.flush()
        except (ssl.SSLError, OSError) as e:
            print("refused", host, e, flush=True)


class Server(socketserver.ThreadingTCPServer):
    daemon_threads = True
    allow_reuse_address = True
    address_family = socket.AF_INET


with Server(("127.0.0.1", 0), Handler) as server:
    args.port_file.write_text(str(server.server_address[1]))
    server.serve_forever()
