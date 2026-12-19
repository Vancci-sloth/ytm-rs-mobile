"""A mobile-network simulator as an HTTP CONNECT proxy.

Every connection through it shares one radio link: a downlink and an uplink with their
own rates (token buckets with a small burst), a one-way delay each way (RTT/2), TCP's
slow start per connection (a window of 10 segments that doubles each round trip, and
starts over after a second idle), and the TCP handshake's round trip before the tunnel
opens. `--blackhole-at S`: S seconds after the first connection, every connection open
then goes silent for good, as a cell handover leaves them; new ones work.

The lines songs were measured on (December 2026):
    4G       --rtt 70  --down 8000 --up 2000
    3G       --rtt 200 --down 1500 --up 500
    weak 3G  --rtt 350 --down 500  --up 200

python mobile/tools/netsim.py --port 8899 --rtt 200 --down 1500 --up 500
YTM_NETSIM=http://127.0.0.1:8899 YTM_BENCH_PLAY=45 cargo test -- --ignored mobile_network_live --nocapture
"""

import argparse
import asyncio
import time

MSS = 1460
INIT_CWND = 10 * MSS
CHUNK = 4096


class Link:
    def __init__(self, kbps, burst_s=0.03):
        self.rate = kbps * 1000 / 8  # bytes/s
        self.burst = max(16384, self.rate * burst_s)
        self.free_at = 0.0
        self.lock = asyncio.Lock()

    async def send(self, n):
        """Wait for `n` bytes to go through the link."""
        async with self.lock:
            now = time.monotonic()
            start = max(self.free_at, now - self.burst / self.rate)
            self.free_at = start + n / self.rate
            wait = self.free_at - now
        if wait > 0:
            await asyncio.sleep(wait)


class SlowStart:
    def __init__(self, rtt):
        self.rtt = rtt
        self.cwnd = INIT_CWND
        self.window_start = None
        self.sent = 0
        self.last = time.monotonic()

    async def send(self, n):
        now = time.monotonic()
        if self.rtt <= 0:
            return
        if now - self.last > max(1.0, 2 * self.rtt):
            self.cwnd = INIT_CWND
            self.window_start = None
        if self.window_start is None:
            self.window_start = now
            self.sent = 0
        while self.sent + n > self.cwnd:
            next_window = self.window_start + self.rtt
            if next_window > now:
                await asyncio.sleep(next_window - now)
            now = time.monotonic()
            self.window_start = now
            self.sent = 0
            self.cwnd = min(self.cwnd * 2, 4 * 1024 * 1024)
        self.sent += n
        self.last = time.monotonic()


class Stats:
    conns = 0
    down_bytes = 0
    first_conn_at = None


async def pump(reader, writer, link, delay, slow, dead, count=False):
    """Copy `reader` to `writer` through `link`, `delay` s later, in order."""
    queue = asyncio.Queue()

    async def deliver():
        while True:
            item = await queue.get()
            if item is None:
                break
            at, data = item
            wait = at - time.monotonic()
            if wait > 0:
                await asyncio.sleep(wait)
            if dead():
                continue
            writer.write(data)
            await writer.drain()
        try:
            writer.close()
        except Exception:
            pass

    task = asyncio.create_task(deliver())
    try:
        while True:
            data = await reader.read(CHUNK)
            if not data:
                break
            if dead():
                # Swallowed: the other end never hears of it, nor of a close.
                continue
            if slow is not None:
                await slow.send(len(data))
            await link.send(len(data))
            if count:
                Stats.down_bytes += len(data)
            await queue.put((time.monotonic() + delay, data))
    except (ConnectionError, OSError):
        pass
    if dead():
        await asyncio.sleep(3600)
    await queue.put(None)
    await task


async def handle(client_r, client_w, args, down, up):
    try:
        head = await client_r.readuntil(b"\r\n\r\n")
    except Exception:
        client_w.close()
        return
    line = head.split(b"\r\n", 1)[0].decode()
    method, target, _ = line.split(" ", 2)
    if method != "CONNECT":
        client_w.write(b"HTTP/1.1 405 Method Not Allowed\r\n\r\n")
        client_w.close()
        return
    host, port = target.rsplit(":", 1)
    now = time.monotonic()
    if Stats.first_conn_at is None:
        Stats.first_conn_at = now
    Stats.conns += 1
    opened = now
    rtt = args.rtt / 1000

    def dead():
        if args.blackhole_at is None:
            return False
        cut = Stats.first_conn_at + args.blackhole_at
        return opened < cut <= time.monotonic()

    try:
        up_r, up_w = await asyncio.open_connection(host, int(port))
    except Exception:
        client_w.write(b"HTTP/1.1 502 Bad Gateway\r\n\r\n")
        client_w.close()
        return
    # The TCP handshake over the radio link.
    await asyncio.sleep(rtt)
    client_w.write(b"HTTP/1.1 200 Connection established\r\n\r\n")
    await client_w.drain()
    await asyncio.gather(
        pump(client_r, up_w, up, rtt / 2, None, dead),
        pump(up_r, client_w, down, rtt / 2, SlowStart(rtt), dead, count=True),
        return_exceptions=True,
    )


async def main():
    p = argparse.ArgumentParser()
    p.add_argument("--port", type=int, default=8899)
    p.add_argument("--rtt", type=float, default=200, help="ms")
    p.add_argument("--down", type=float, default=1500, help="kbps")
    p.add_argument("--up", type=float, default=500, help="kbps")
    p.add_argument("--blackhole-at", type=float, default=None, help="s after the first connection")
    args = p.parse_args()
    down, up = Link(args.down), Link(args.up)
    server = await asyncio.start_server(lambda r, w: handle(r, w, args, down, up), "127.0.0.1", args.port)
    print(f"netsim on 127.0.0.1:{args.port}: rtt {args.rtt} ms, down {args.down} kbps, up {args.up} kbps", flush=True)
    async with server:
        await server.serve_forever()


if __name__ == "__main__":
    asyncio.run(main())
