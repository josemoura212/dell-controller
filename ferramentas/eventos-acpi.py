import socket, struct, sys, time
NETLINK_GENERIC = 16
def attr(t, d): 
    n = 4 + len(d); return struct.pack("HH", n, t) + d + b"\0" * (-n % 4)
s = socket.socket(socket.AF_NETLINK, socket.SOCK_RAW, NETLINK_GENERIC); s.bind((0, 0))
corpo = struct.pack("BBH", 3, 1, 0) + attr(2, b"acpi_event\0")
s.send(struct.pack("IHHII", 16 + len(corpo), 0x10, 1, 1, 0) + corpo)
d = s.recv(8192); i = 20; grupo = None
def anda(b):
    i = 0
    while i + 4 <= len(b):
        n, t = struct.unpack_from("HH", b, i)
        if n < 4: break
        yield t & 0x3fff, b[i+4:i+n]; i += (n + 3) & ~3
for t, v in anda(d[20:]):
    if t == 7:
        for _, g in anda(v):
            a = dict(anda(g)); grupo = struct.unpack("I", a[2])[0]
print("grupo", grupo, flush=True)
s.setsockopt(270, 1, grupo)
s.settimeout(1); fim = time.time() + float(sys.argv[1])
while time.time() < fim:
    try: d = s.recv(8192)
    except TimeoutError: continue
    for t, v in anda(d[20:]):
        cls, bus, typ, data = struct.unpack("20s15sxII", v[:44])
        z = lambda x: x.split(b"\0")[0].decode(errors="replace")
        print(time.strftime("%T"), z(cls), z(bus), hex(typ), hex(data), flush=True)
