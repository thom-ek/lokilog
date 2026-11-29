"""Pushes synthetic logs to Loki: a JSON-logging API, a logfmt worker and a plain-text nginx.

On start it backfills the last 2 hours, then keeps writing a few lines per second.
"""

import json
import os
import random
import time
import urllib.request

LOKI = os.environ.get("LOKI_URL", "http://localhost:3100") + "/loki/api/v1/push"
USERS = ["alice", "bob", "carol", "dave", "erin"]
PATHS = ["/api/orders", "/api/users", "/api/login", "/api/cart", "/health"]


def level():
    return random.choices(["debug", "info", "warn", "error"], [20, 60, 15, 5])[0]


def api_line(lvl):
    status = 500 if lvl == "error" else random.choice([200, 200, 201, 404]) if lvl != "warn" else 429
    return json.dumps({
        "level": lvl,
        "msg": "request failed: upstream timeout" if lvl == "error" else "request handled",
        "method": random.choice(["GET", "POST"]),
        "path": random.choice(PATHS),
        "status": status,
        "duration_ms": random.randint(2, 900 if lvl != "error" else 5000),
        "user": random.choice(USERS),
        "http": {"client_ip": f"10.0.0.{random.randint(1, 50)}"},
    })


def worker_line(lvl):
    job = random.choice(["send-email", "resize-image", "sync-inventory"])
    msg = "job failed" if lvl == "error" else "job done"
    line = f'level={lvl} job={job} msg="{msg}" attempt={random.randint(1, 3)} took={random.randint(5, 2000)}ms'
    if lvl == "error":
        line += '\nTraceback (most recent call last):\n  File "worker.py", line 42, in run\nTimeoutError: smtp timeout'
    return line


def nginx_line(_lvl):
    return (f'10.0.0.{random.randint(1, 50)} - - "{random.choice(["GET", "POST"])} {random.choice(PATHS)} HTTP/1.1" '
            f'{random.choice([200, 200, 304, 404, 502])} {random.randint(100, 9000)}')


STREAMS = [
    ({"app": "api", "env": "prod", "namespace": "shop"}, api_line),
    ({"app": "api", "env": "stage", "namespace": "shop"}, api_line),
    ({"app": "worker", "env": "prod", "namespace": "shop"}, worker_line),
    ({"app": "nginx", "env": "prod", "namespace": "edge"}, nginx_line),
]


def generate(ts_ns, n):
    batch = {}
    for i in range(n):
        labels, fn = random.choice(STREAMS)
        key = json.dumps(labels, sort_keys=True)
        batch.setdefault(key, (labels, []))[1].append([str(ts_ns + i * 1000), fn(level())])
    return {json.dumps(l): v for l, v in batch.values()}


def send(ts_ns, n):
    batch = generate(ts_ns, n)
    body = json.dumps({"streams": [{"stream": json.loads(k), "values": v} for k, v in batch.items()]}).encode()
    req = urllib.request.Request(LOKI, body, {"Content-Type": "application/json"})
    urllib.request.urlopen(req, timeout=10).read()


def main():
    for _ in range(60):
        try:
            # Probe /ready rather than pushing: a fresh entry would make Loki reject the older backfill.
            urllib.request.urlopen(LOKI.replace("/loki/api/v1/push", "/ready"), timeout=5).read()
            break
        except Exception as e:  # Loki still starting
            print("waiting for loki:", e)
            time.sleep(2)

    now = time.time_ns()
    start = now - 2 * 3600 * 10**9
    step = 10 * 10**9
    for ts in range(start, now, step):
        send(ts, random.randint(5, 40))
    print("backfill done")

    while True:
        send(time.time_ns(), random.randint(1, 6))
        time.sleep(1)


if __name__ == "__main__":
    main()
