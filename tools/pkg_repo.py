#!/usr/bin/env python3
"""
retro_os package repository server.

Hosts .nf (Nano Format) app packages and provides:
  GET  /packages/<name>.nf   - download a package
  GET  /packages.index       - list of all available packages
  POST /upload               - upload a new .nf package (multipart/form-data)

Usage:
    python3 tools/pkg_repo.py [--port 8080] [--dir ./packages]

Then users can:
    pkg repo add http://your-server:8080
    pkg update
    pkg install <app>
"""

import http.server
import os
import sys
import argparse
import mimetypes
from urllib.parse import unquote

PACKAGES_DIR = "packages"
INDEX_FILE = "packages.index"


def build_index(packages_dir):
    """Build packages.index listing all .nf files."""
    entries = []
    if os.path.isdir(packages_dir):
        for fname in sorted(os.listdir(packages_dir)):
            if fname.endswith(".nf"):
                fpath = os.path.join(packages_dir, fname)
                size = os.path.getsize(fpath)
                entries.append(f"{fname} {size}")
    return "\n".join(entries) + "\n" if entries else ""


class RepoHandler(http.server.BaseHTTPRequestHandler):
    packages_dir = PACKAGES_DIR

    def log_message(self, format, *args):
        sys.stderr.write("%s - - [%s] %s\n" %
                         (self.address_string(),
                          self.log_date_time_string(),
                          format % args))

    def do_GET(self):
        path = unquote(self.path)

        if path == "/" or path == "/index.html":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            html = f"""<html><body>
            <h1>retro_os Package Repository</h1>
            <p>Available packages:</p>
            <ul>
            {''.join(f'<li><a href="/packages/{e}">{e}</a></li>' for e in os.listdir(self.packages_dir) if e.endswith(".nf")) if os.path.isdir(self.packages_dir) else ""}
            </ul>
            <p><a href="/packages.index">Package Index</a></p>
            <p>Upload: POST to /upload with form field 'package'</p>
            </body></html>"""
            self.wfile.write(html.encode())
            return

        if path == "/packages.index":
            index = build_index(self.packages_dir)
            self.send_response(200)
            self.send_header("Content-Type", "text/plain")
            self.end_headers()
            self.wfile.write(index.encode())
            return

        if path.startswith("/packages/"):
            fname = path[len("/packages/"):]
            fpath = os.path.join(self.packages_dir, fname)
            if os.path.isfile(fpath) and fname.endswith(".nf"):
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Content-Length", str(os.path.getsize(fpath)))
                self.end_headers()
                with open(fpath, "rb") as f:
                    self.wfile.write(f.read())
                return
            self.send_error(404, "Package not found")
            return

        self.send_error(404, "Not found")

    def do_POST(self):
        if self.path == "/upload":
            content_length = int(self.headers.get('Content-Length', 0))
            boundary = None
            ctype = self.headers.get('Content-Type', '')
            if 'boundary=' in ctype:
                boundary = ctype.split('boundary=')[1].encode()

            if not boundary:
                self.send_error(400, "Missing boundary")
                return

            body = self.rfile.read(content_length)

            # Simple multipart parser
            parts = body.split(b'--' + boundary)
            for part in parts:
                if b'Content-Disposition' not in part:
                    continue
                if b'name="package"' not in part:
                    continue
                # Extract filename
                header_part = part.split(b'\r\n\r\n', 1)
                if len(header_part) < 2:
                    continue
                headers = header_part[0].decode('utf-8', errors='replace')
                fname = None
                for line in headers.split('\r\n'):
                    if 'filename=' in line:
                        fname = line.split('filename=')[1].strip('"')
                        break
                if not fname:
                    continue
                # Ensure .nf extension
                if not fname.endswith('.nf'):
                    fname += '.nf'
                data = header_part[1]
                # Strip trailing \r\n
                if data.endswith(b'\r\n'):
                    data = data[:-2]
                fpath = os.path.join(self.packages_dir, fname)
                os.makedirs(self.packages_dir, exist_ok=True)
                with open(fpath, 'wb') as f:
                    f.write(data)
                self.send_response(200)
                self.send_header("Content-Type", "text/plain")
                self.end_headers()
                self.wfile.write(f"Uploaded {fname}\n".encode())
                return

            self.send_error(400, "No package file found")
            return

        self.send_error(404, "Not found")


def main():
    parser = argparse.ArgumentParser(description='retro_os package repository')
    parser.add_argument('--port', type=int, default=8080, help='Port to listen on')
    parser.add_argument('--dir', default='packages', help='Packages directory')
    args = parser.parse_args()

    RepoHandler.packages_dir = args.dir
    os.makedirs(args.dir, exist_ok=True)

    # Build initial index
    index = build_index(args.dir)
    index_path = os.path.join(args.dir, INDEX_FILE)
    with open(index_path, 'w') as f:
        f.write(index)

    server = http.server.HTTPServer(('0.0.0.0', args.port), RepoHandler)
    print(f"retro_os package repository on port {args.port}")
    print(f"Packages directory: {os.path.abspath(args.dir)}")
    print(f"Repo URL: http://localhost:{args.port}/")
    print(f"Users can run: pkg repo add http://<your-server>:{args.port}/")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nShutting down...")
        server.server_close()


if __name__ == "__main__":
    main()
