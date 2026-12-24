"""Static analysis helpers for ck3.exe (function table, xrefs, RTTI, annotated disassembly)."""
import bisect, os, re, struct, sys
import numpy as np
import pefile
from iced_x86 import Decoder, Formatter, FormatterSyntax, FlowControl, OpKind, Register

EXE = os.environ.get(
    "CK3_EXE",
    r"C:/Program Files (x86)/Steam/steamapps/common/Crusader Kings III/binaries/ck3.exe",
)
BASE = 0x140000000


class Image:
    def __init__(self, path=EXE):
        pe = pefile.PE(path, fast_load=True)
        raw = open(path, "rb").read()
        size = pe.OPTIONAL_HEADER.SizeOfImage
        self.mem = bytearray(size)
        self.sec = {}
        for s in pe.sections:
            n = s.Name.rstrip(b"\0").decode()
            d = raw[s.PointerToRawData : s.PointerToRawData + min(s.SizeOfRawData, s.Misc_VirtualSize)]
            self.mem[s.VirtualAddress : s.VirtualAddress + len(d)] = d
            self.sec[n] = (s.VirtualAddress, s.Misc_VirtualSize)
        self.mem = bytes(self.mem)
        self.np = np.frombuffer(self.mem, dtype=np.uint8)
        # functions, with chained unwind entries merged into their parent
        va, vs = self.sec[".pdata"]
        t = np.frombuffer(self.mem[va : va + vs // 12 * 12], dtype="<u4").reshape(-1, 3)
        t = t[t[:, 0] != 0]
        self.parent = {}
        starts = []
        for b, e, u in t.tolist():
            if self.mem[u] >> 3 & 4:  # UNW_FLAG_CHAININFO
                n = self.mem[u + 2]
                off = u + 4 + ((n + 1) & ~1) * 2
                self.parent[b] = struct.unpack_from("<I", self.mem, off)[0]
            starts.append((b, e))
        starts.sort()
        self.starts = [s for s, _ in starts]
        self.ends = [e for _, e in starts]
        self.chunks = {}
        for b, e in starts:
            self.chunks.setdefault(self.root(b), []).append((b, e))
        self._rel = None

    def root(self, b):
        while b in self.parent:
            b = self.parent[b]
        return b

    def func(self, rva):
        i = bisect.bisect_right(self.starts, rva) - 1
        if i >= 0 and rva < self.ends[i]:
            return self.root(self.starts[i])
        return None

    def xrefs(self, target, tail=(0,)):
        """rva positions of the disp32 field of rip-relative / call operands that hit target"""
        va, vs = self.sec[".text"]
        if self._rel is None:
            self._rel = []
            for a in range(4):
                n = (vs - a) // 4
                arr = np.frombuffer(self.mem, dtype="<i4", count=n, offset=va + a)
                self._rel.append((a, arr))
        out = []
        for a, arr in self._rel:
            pos = np.arange(len(arr), dtype=np.int64) * 4 + va + a
            tgt = pos + 4 + arr
            for t in tail:
                out += pos[tgt + t == target].tolist()
        return sorted(out)

    def refs_to(self, target):
        """[(func, site)] including instructions with trailing immediates"""
        r = []
        for p in self.xrefs(target, tail=(0, 1, 2, 4)):
            f = self.func(p)
            if f is not None:
                r.append((f, p))
        return r

    def callers(self, f):
        return [(g, p - 1) for g, p in self.refs_to(f) if self.mem[p - 1] in (0xE8, 0xE9)]

    def ptrs(self, target):
        """data slots holding an absolute pointer to target (vtables, tables)"""
        pat = struct.pack("<Q", BASE + target)
        out, i = [], 0
        while (i := self.mem.find(pat, i)) >= 0:
            out.append(i)
            i += 1
        return out

    def find(self, s):
        if isinstance(s, str):
            s = s.encode()
        out, i = [], 0
        while (i := self.mem.find(s, i)) >= 0:
            out.append(i)
            i += 1
        return out

    def cstr(self, rva, lim=90):
        if not (0 < rva < len(self.mem)):
            return None
        e = self.mem.find(b"\0", rva, rva + lim)
        b = self.mem[rva : e if e >= 0 else rva + lim]
        if len(b) >= 3 and all(32 <= c < 127 for c in b):
            return b.decode()

    def str_refs(self, text, whole=True):
        out = []
        for p in self.find((b"\0" + text.encode() + b"\0") if whole else text.encode()):
            out += self.refs_to(p + (1 if whole else 0))
        return out

    def vtables(self, mangled):
        """vtable rvas for an RTTI type name such as .?AVCUnit@@"""
        res = []
        for p in self.find(mangled.encode() + b"\0"):
            td = p - 16
            for i in self.find(struct.pack("<I", td)):
                col = i - 12
                if struct.unpack_from("<I", self.mem, col)[0] == 1 and struct.unpack_from("<I", self.mem, col + 20)[0] == col:
                    off = struct.unpack_from("<I", self.mem, col + 4)[0]
                    res += [(q + 8, off) for q in self.ptrs(col)]
        return res

    def rtti_at(self, vt):
        try:
            col = struct.unpack_from("<Q", self.mem, vt - 8)[0] - BASE
            if not 0 < col < len(self.mem) - 24:
                return None
            sig, _, _, td, _, me = struct.unpack_from("<6I", self.mem, col)
            if sig == 1 and me == col:
                return self.cstr(td + 16, 160)
        except struct.error:
            pass

    def dis(self, f, lim=100000, out=sys.stdout):
        fmt = Formatter(FormatterSyntax.INTEL)
        fmt.hex_prefix, fmt.hex_suffix = "0x", ""
        fmt.rip_relative_addresses = False
        n = 0
        for b, e in self.chunks.get(f, [(f, f + 0x200)]):
            print(f"--- chunk {b:x}-{e:x}", file=out)
            for ins in Decoder(64, self.mem[b:e], ip=BASE + b):
                note = ""
                if ins.is_ip_rel_memory_operand:
                    t = ins.ip_rel_memory_address - BASE
                    s = self.cstr(t)
                    v = self.rtti_at(t) if self.sec[".rdata"][0] <= t < self.sec[".data"][0] else None
                    if v:
                        note = f"  ; vt {v}"
                    elif s:
                        note = f"  ; '{s}'"
                    elif t < self.sec[".data"][0] and t + 8 < len(self.mem):
                        q, fl = struct.unpack_from("<Q", self.mem, t)[0], struct.unpack_from("<f", self.mem, t)[0]
                        note = f"  ; ={q:#x} f={fl:g}"
                elif ins.is_call_near or ins.is_jmp_near:
                    t = ins.near_branch_target - BASE
                    if self.func(t) != f:
                        note = "  ; ext"
                print(f"{ins.ip - BASE:8x}  {fmt.format(ins).replace('0x14', '0x14', 1)}{note}", file=out)
                n += 1
                if n >= lim:
                    return


if __name__ == "__main__":
    im = Image()
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "dis":
        for a in args:
            im.dis(im.func(int(a, 16)) or int(a, 16))
    elif cmd == "callers":
        for a in args:
            t = int(a, 16)
            c = im.callers(t)
            print(a, "callers", len(c), [(hex(f), hex(p)) for f, p in c[:60]], "ptrs", [hex(x) for x in im.ptrs(t)[:20]])
    elif cmd == "str":
        for a in args:
            print(a, [(hex(f), hex(p)) for f, p in im.str_refs(a)[:40]])
    elif cmd == "refs":
        for a in args:
            print(a, [(hex(f), hex(p)) for f, p in im.refs_to(int(a, 16))[:80]])
    elif cmd == "vt":
        for a in args:
            for vt, off in im.vtables(a):
                fs = []
                while True:
                    q = struct.unpack_from("<Q", im.mem, vt + 8 * len(fs))[0] - BASE
                    if not (im.sec[".text"][0] <= q < im.sec[".rdata"][0]):
                        break
                    fs.append(q)
                print(a, "vt", hex(vt), "off", off, "n", len(fs), [hex(x) for x in fs[:80]])
