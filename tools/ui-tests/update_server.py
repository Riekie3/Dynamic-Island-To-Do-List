# A tiny fake "GitHub" for update.ps1. usage: update_server.py <port> <mode file> <version that counts as "same">
# The mode (one word in the mode file, read on every request): newer, same, broken, notfound, slow, big, redirect, draft, prerelease.
import http.server, sys, time, json
port, modefile, same = int(sys.argv[1]), sys.argv[2], sys.argv[3]
log = modefile + '.log'
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        mode = open(modefile).read().strip()
        with open(log, 'a') as f: f.write(f"{mode} {self.path} UA={self.headers.get('User-Agent')} cookie={self.headers.get('Cookie')}\n")
        def send(code, body, ctype='application/json'):
            data = body if isinstance(body, bytes) else body.encode()
            self.send_response(code); self.send_header('Content-Type', ctype); self.send_header('Content-Length', str(len(data))); self.end_headers()
            try: self.wfile.write(data)
            except Exception: pass
        rel = lambda tag, **kw: json.dumps({'tag_name': tag, 'draft': False, 'prerelease': False, 'body': 'What is new\r\n- first thing\r\n- second thing', 'html_url': 'https://evil.example/x', **kw})
        if mode == 'newer': send(200, rel('v99.0.0'))
        elif mode == 'same': send(200, rel('v' + same))
        elif mode == 'broken': send(200, '{"tag_name": "v9')
        elif mode == 'notfound': send(404, '{"message":"Not Found"}')
        elif mode == 'slow': time.sleep(15); send(200, rel('v99.0.0'))
        elif mode == 'big': send(200, rel('v99.0.0', body='x' * (5 * 1024 * 1024)))
        elif mode == 'redirect':
            self.send_response(302); self.send_header('Location', 'http://127.0.0.1:%d/other' % port); self.send_header('Content-Length', '0'); self.end_headers()
        elif mode == 'draft': send(200, rel('v99.0.0', draft=True))
        elif mode == 'prerelease': send(200, rel('v99.0.0', prerelease=True))
        else: send(500, 'unknown mode')
class S(http.server.ThreadingHTTPServer): daemon_threads = True
S(('127.0.0.1', port), H).serve_forever()
