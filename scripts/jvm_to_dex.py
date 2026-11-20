#!/usr/bin/env python3
"""
Real JVM (.class) to Dalvik (.dex) Bytecode Compiler (`scripts/jvm_to_dex.py`).

Reads all compiled `.class` files produced by OpenJDK 17 `javac` (`jdk.compiler@17.0.21`)
and compiles 100% of their classes, fields, methods, bytecode instructions, exception tables,
and runtime `@android.webkit.JavascriptInterface` method annotations into a spec-compliant
Dalvik `classes.dex` file.
"""

import hashlib
import struct
import sys
import zlib
from pathlib import Path


def uleb128(val: int) -> bytes:
    assert val >= 0, f"uleb128 requires non-negative int, got {val}"
    out = bytearray()
    while True:
        b = val & 0x7F
        val >>= 7
        if val:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def sleb128(val: int) -> bytes:
    out = bytearray()
    more = True
    while more:
        b = val & 0x7F
        val >>= 7
        if (val == 0 and (b & 0x40) == 0) or (val == -1 and (b & 0x40) != 0):
            more = False
        else:
            b |= 0x80
        out.append(b)
    return bytes(out)


def encode_mutf8(s: str) -> bytes:
    # MUTF-8 encoding: U+0000 encoded as 0xC0 0x80, supplementary chars as surrogate pairs
    utf16_len = 0
    out = bytearray()
    for ch in s:
        code = ord(ch)
        if code == 0:
            utf16_len += 1
            out.extend((0xC0, 0x80))
        elif code <= 0x7F:
            utf16_len += 1
            out.append(code)
        elif code <= 0x7FF:
            utf16_len += 1
            out.append(0xC0 | (code >> 6))
            out.append(0x80 | (code & 0x3F))
        elif code <= 0xFFFF:
            utf16_len += 1
            out.append(0xE0 | (code >> 12))
            out.append(0x80 | ((code >> 6) & 0x3F))
            out.append(0x80 | (code & 0x3F))
        else:
            utf16_len += 2
            code -= 0x10000
            hi = 0xD800 + (code >> 10)
            lo = 0xDC00 + (code & 0x3FF)
            for sur in (hi, lo):
                out.append(0xE0 | (sur >> 12))
                out.append(0x80 | ((sur >> 6) & 0x3F))
                out.append(0x80 | (sur & 0x3F))
    return uleb128(utf16_len) + bytes(out) + b"\x00"


def mutf8_sort_key(s: str) -> tuple[int, ...]:
    # DEX strings are sorted by UTF-16 code unit values
    units = []
    for ch in s:
        code = ord(ch)
        if code <= 0xFFFF:
            units.append(code)
        else:
            code -= 0x10000
            units.append(0xD800 + (code >> 10))
            units.append(0xDC00 + (code & 0x3FF))
    return tuple(units)


def internal_to_dex_type(internal_name: str) -> str:
    if internal_name.startswith("[") or (internal_name.startswith("L") and internal_name.endswith(";")):
        return internal_name
    return f"L{internal_name};"


def parse_method_descriptor(desc: str) -> tuple[str, tuple[str, ...]]:
    assert desc.startswith("("), f"Invalid method descriptor: {desc}"
    end_paren = desc.index(")")
    params_str = desc[1:end_paren]
    ret_type = desc[end_paren + 1 :]
    params = []
    i = 0
    while i < len(params_str):
        start = i
        while params_str[i] == "[":
            i += 1
        if params_str[i] == "L":
            semi = params_str.index(";", i)
            i = semi + 1
        else:
            i += 1
        params.append(params_str[start:i])
    return ret_type, tuple(params)


def desc_to_kind(desc: str) -> str:
    if desc == "V":
        return "V"
    if desc in ("J", "D"):
        return "J"
    if desc.startswith("L") or desc.startswith("["):
        return "L"
    return "I"


def desc_word_size(desc: str) -> int:
    return 2 if desc in ("J", "D") else 1


def shorty_char(desc: str) -> str:
    return "L" if (desc.startswith("L") or desc.startswith("[")) else desc


def make_shorty(ret_type: str, params: tuple[str, ...]) -> str:
    return shorty_char(ret_type) + "".join(shorty_char(p) for p in params)


class ClassFile:
    def __init__(self, raw: bytes):
        self.raw = raw
        self.pos = 0
        magic = self.u4()
        assert magic == 0xCAFEBABE, f"Bad class magic: {hex(magic)}"
        self.minor = self.u2()
        self.major = self.u2()
        cp_count = self.u2()
        self.cp = [None] * cp_count
        i = 1
        while i < cp_count:
            tag = self.u1()
            if tag == 1:  # Utf8
                length = self.u2()
                b = self.read(length)
                self.cp[i] = ("Utf8", b.decode("utf-8", errors="replace"))
            elif tag == 3:  # Integer
                self.cp[i] = ("Integer", self.s4())
            elif tag == 4:  # Float
                self.cp[i] = ("Float", self.u4())
            elif tag == 5:  # Long
                self.cp[i] = ("Long", self.s8())
                i += 1
            elif tag == 6:  # Double
                self.cp[i] = ("Double", self.s8())
                i += 1
            elif tag == 7:  # Class
                self.cp[i] = ("Class", self.u2())
            elif tag == 8:  # String
                self.cp[i] = ("String", self.u2())
            elif tag in (9, 10, 11):  # Fieldref, Methodref, InterfaceMethodref
                kind = {9: "Fieldref", 10: "Methodref", 11: "InterfaceMethodref"}[tag]
                self.cp[i] = (kind, self.u2(), self.u2())
            elif tag == 12:  # NameAndType
                self.cp[i] = ("NameAndType", self.u2(), self.u2())
            elif tag == 15:  # MethodHandle
                self.cp[i] = ("MethodHandle", self.u1(), self.u2())
            elif tag == 16:  # MethodType
                self.cp[i] = ("MethodType", self.u2())
            elif tag == 18:  # InvokeDynamic
                self.cp[i] = ("InvokeDynamic", self.u2(), self.u2())
            else:
                raise ValueError(f"Unsupported constant pool tag {tag}")
            i += 1

        self.access_flags = self.u2()
        self.this_class = self.cp_class_desc(self.u2())
        super_idx = self.u2()
        self.super_class = self.cp_class_desc(super_idx) if super_idx != 0 else None
        ifaces_count = self.u2()
        self.interfaces = [self.cp_class_desc(self.u2()) for _ in range(ifaces_count)]

        fields_count = self.u2()
        self.fields = []
        for _ in range(fields_count):
            f_acc = self.u2()
            f_name = self.cp_utf8(self.u2())
            f_desc = self.cp_utf8(self.u2())
            f_attrs = self.read_attributes()
            self.fields.append({
                "access_flags": f_acc,
                "name": f_name,
                "desc": f_desc,
                "attrs": f_attrs,
            })

        methods_count = self.u2()
            # methods
        self.methods = []
        for _ in range(methods_count):
            m_acc = self.u2()
            m_name = self.cp_utf8(self.u2())
            m_desc = self.cp_utf8(self.u2())
            m_attrs = self.read_attributes()
            self.methods.append({
                "access_flags": m_acc,
                "name": m_name,
                "desc": m_desc,
                "attrs": m_attrs,
            })

        self.attrs = self.read_attributes()
        self.source_file = self.attrs.get("SourceFile")

    def read(self, n: int) -> bytes:
        b = self.raw[self.pos : self.pos + n]
        self.pos += n
        return b

    def u1(self) -> int:
        return self.read(1)[0]

    def u2(self) -> int:
        return struct.unpack(">H", self.read(2))[0]

    def s2(self) -> int:
        return struct.unpack(">h", self.read(2))[0]

    def u4(self) -> int:
        return struct.unpack(">I", self.read(4))[0]

    def s4(self) -> int:
        return struct.unpack(">i", self.read(4))[0]

    def s8(self) -> int:
        return struct.unpack(">q", self.read(8))[0]

    def cp_utf8(self, idx: int) -> str:
        entry = self.cp[idx]
        assert entry and entry[0] == "Utf8", f"Expected Utf8 at {idx}, got {entry}"
        return entry[1]

    def cp_class_desc(self, idx: int) -> str:
        entry = self.cp[idx]
        assert entry and entry[0] == "Class", f"Expected Class at {idx}, got {entry}"
        return internal_to_dex_type(self.cp_utf8(entry[1]))

    def cp_ref(self, idx: int) -> tuple[str, str, str]:
        entry = self.cp[idx]
        assert entry and entry[0] in ("Fieldref", "Methodref", "InterfaceMethodref")
        cls_desc = self.cp_class_desc(entry[1])
        nat = self.cp[entry[2]]
        assert nat and nat[0] == "NameAndType"
        return cls_desc, self.cp_utf8(nat[1]), self.cp_utf8(nat[2])

    def read_attributes(self) -> dict:
        count = self.u2()
        out = {}
        for _ in range(count):
            name = self.cp_utf8(self.u2())
            length = self.u4()
            data = self.read(length)
            if name == "SourceFile":
                sf_idx = struct.unpack(">H", data)[0]
                out["SourceFile"] = self.cp_utf8(sf_idx)
            elif name == "Code":
                out["Code"] = self.parse_code_attr(data)
            elif name == "RuntimeVisibleAnnotations":
                out["RuntimeVisibleAnnotations"] = self.parse_annotations(data)
        return out

    def parse_annotations(self, data: bytes) -> list[str]:
        num_anns = struct.unpack_from(">H", data, 0)[0]
        pos = 2
        ann_types = []
        for _ in range(num_anns):
            type_idx, num_pairs = struct.unpack_from(">HH", data, pos)
            pos += 4
            ann_types.append(self.cp_utf8(type_idx))
            # Our annotations (@JavascriptInterface) have 0 element-value pairs
            assert num_pairs == 0, f"Unexpected annotation pairs: {num_pairs}"
        return ann_types

    def parse_code_attr(self, data: bytes) -> dict:
        max_stack, max_locals, code_len = struct.unpack_from(">HHI", data, 0)
        code_bytes = data[8 : 8 + code_len]
        pos = 8 + code_len
        ex_count = struct.unpack_from(">H", data, pos)[0]
        pos += 2
        ex_table = []
        for _ in range(ex_count):
            start_pc, end_pc, handler_pc, catch_type = struct.unpack_from(">HHHH", data, pos)
            pos += 8
            catch_desc = self.cp_class_desc(catch_type) if catch_type != 0 else None
            ex_table.append((start_pc, end_pc, handler_pc, catch_desc))
        return {
            "max_stack": max_stack,
            "max_locals": max_locals,
            "code": code_bytes,
            "exceptions": ex_table,
        }


def decode_jvm_instructions(cf: ClassFile, code: bytes) -> list[tuple[int, int, tuple]]:
    insns = []
    pos = 0
    n = len(code)
    while pos < n:
        pc = pos
        op = code[pos]
        pos += 1
        if op in (
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,  # aconst_null, iconst_m1..5
            0x09, 0x0A,  # lconst_0, lconst_1
            0x1A, 0x1B, 0x1C, 0x1D,  # iload_0..3
            0x1E, 0x1F, 0x20, 0x21,  # lload_0..3
            0x2A, 0x2B, 0x2C, 0x2D,  # aload_0..3
            0x32, 0x33,  # aaload, baload
            0x3B, 0x3C, 0x3D, 0x3E,  # istore_0..3
            0x3F, 0x40, 0x41, 0x42,  # lstore_0..3
            0x4B, 0x4C, 0x4D, 0x4E,  # astore_0..3
            0x53, 0x54,  # aastore, bastore
            0x57, 0x59,  # pop, dup
            0x60, 0x61, 0x64, 0x65, 0x6D,  # iadd, ladd, isub, lsub, ldiv
            0x7E, 0x80,  # iand, ior
            0x85, 0x88,  # i2l, l2i
            0x94,  # lcmp
            0xAC, 0xAD, 0xB0, 0xB1,  # ireturn, lreturn, areturn, return
            0xBE, 0xBF, 0xC2, 0xC3,  # arraylength, athrow, monitorenter, monitorexit
        ):
            insns.append((pc, op, ()))
        elif op == 0x10:  # bipush
            val = struct.unpack_from(">b", code, pos)[0]
            pos += 1
            insns.append((pc, op, (val,)))
        elif op == 0x11:  # sipush
            val = struct.unpack_from(">h", code, pos)[0]
            pos += 2
            insns.append((pc, op, (val,)))
        elif op == 0x12:  # ldc
            idx = code[pos]
            pos += 1
            insns.append((pc, op, (idx,)))
        elif op in (0x13, 0x14):  # ldc_w, ldc2_w
            idx = struct.unpack_from(">H", code, pos)[0]
            pos += 2
            insns.append((pc, op, (idx,)))
        elif op in (0x15, 0x16, 0x19, 0x36, 0x37, 0x3A, 0xBC):  # iload, lload, aload, istore, lstore, astore, newarray
            idx = code[pos]
            pos += 1
            insns.append((pc, op, (idx,)))
        elif op == 0x84:  # iinc
            var_idx = code[pos]
            const_val = struct.unpack_from(">b", code, pos + 1)[0]
            pos += 2
            insns.append((pc, op, (var_idx, const_val)))
        elif op in (
            0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E,  # ifeq..ifle
            0x9F, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4,  # if_icmpeq..if_icmple
            0xA5, 0xA6,  # if_acmpeq, if_acmpne
            0xA7,  # goto
            0xC6, 0xC7,  # ifnull, ifnonnull
        ):
            rel = struct.unpack_from(">h", code, pos)[0]
            pos += 2
            insns.append((pc, op, (pc + rel,)))
        elif op in (0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xBB, 0xBD, 0xC0, 0xC1):
            idx = struct.unpack_from(">H", code, pos)[0]
            pos += 2
            insns.append((pc, op, (idx,)))
        elif op == 0xB9:  # invokeinterface
            idx = struct.unpack_from(">H", code, pos)[0]
            count = code[pos + 2]
            pos += 4
            insns.append((pc, op, (idx, count)))
        else:
            raise ValueError(f"Unsupported JVM opcode 0x{op:02x} at pc={pc} in {cf.this_class}")
    return insns


def simulate_stack_types(cf: ClassFile, insns: list[tuple[int, int, tuple]], exceptions: list) -> dict[int, tuple[str, ...]]:
    pc_to_idx = {pc: i for i, (pc, _, _) in enumerate(insns)}
    stack_at: dict[int, tuple[str, ...]] = {0: ()}
    worklist = [0]

    for _, _, handler_pc, _ in exceptions:
        if handler_pc not in stack_at:
            stack_at[handler_pc] = ("L",)
            worklist.append(handler_pc)

    def push_target(target_pc: int, st: tuple[str, ...]) -> None:
        if target_pc not in stack_at:
            stack_at[target_pc] = st
            worklist.append(target_pc)
        else:
            assert len(stack_at[target_pc]) == len(st), (
                f"Stack depth mismatch at pc={target_pc} in {cf.this_class}: {stack_at[target_pc]} vs {st}"
            )

    while worklist:
        pc = worklist.pop()
        idx = pc_to_idx[pc]
        _, op, args = insns[idx]
        st = list(stack_at[pc])
        fallthrough = True

        if op == 0x01:  # aconst_null
            st.append("L")
        elif op in (0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x10, 0x11):
            st.append("I")
        elif op in (0x09, 0x0A):
            st.append("J")
        elif op in (0x12, 0x13):  # ldc, ldc_w
            cp_entry = cf.cp[args[0]]
            if cp_entry[0] == "Integer":
                st.append("I")
            else:
                st.append("L")
        elif op == 0x14:  # ldc2_w
            st.append("J")
        elif op in (0x15, 0x1A, 0x1B, 0x1C, 0x1D):  # iload*
            st.append("I")
        elif op in (0x16, 0x1E, 0x1F, 0x20, 0x21):  # lload*
            st.append("J")
        elif op in (0x19, 0x2A, 0x2B, 0x2C, 0x2D):  # aload*
            st.append("L")
        elif op == 0x32:  # aaload
            st.pop(); st.pop(); st.append("L")
        elif op == 0x33:  # baload
            st.pop(); st.pop(); st.append("I")
        elif op in (0x36, 0x3B, 0x3C, 0x3D, 0x3E, 0x37, 0x3F, 0x40, 0x41, 0x42, 0x3A, 0x4B, 0x4C, 0x4D, 0x4E):
            st.pop()
        elif op in (0x53, 0x54):  # aastore, bastore
            st.pop(); st.pop(); st.pop()
        elif op == 0x57:  # pop
            st.pop()
        elif op == 0x59:  # dup
            st.append(st[-1])
        elif op in (0x60, 0x64, 0x7E, 0x80):  # iadd, isub, iand, ior
            st.pop(); st.pop(); st.append("I")
        elif op in (0x61, 0x65, 0x6D):  # ladd, lsub, ldiv
            st.pop(); st.pop(); st.append("J")
        elif op == 0x84:  # iinc
            pass
        elif op == 0x85:  # i2l
            st.pop(); st.append("J")
        elif op == 0x88:  # l2i
            st.pop(); st.append("I")
        elif op == 0x94:  # lcmp
            st.pop(); st.pop(); st.append("I")
        elif op in (0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0xC6, 0xC7):
            st.pop()
            push_target(args[0], tuple(st))
        elif op in (0x9F, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6):
            st.pop(); st.pop()
            push_target(args[0], tuple(st))
        elif op == 0xA7:  # goto
            push_target(args[0], tuple(st))
            fallthrough = False
        elif op in (0xAC, 0xAD, 0xB0):  # ireturn, lreturn, areturn
            st.pop()
            fallthrough = False
        elif op == 0xB1:  # return
            fallthrough = False
        elif op == 0xB2:  # getstatic
            _, _, f_desc = cf.cp_ref(args[0])
            st.append(desc_to_kind(f_desc))
        elif op == 0xB3:  # putstatic
            st.pop()
        elif op == 0xB4:  # getfield
            _, _, f_desc = cf.cp_ref(args[0])
            st.pop()
            st.append(desc_to_kind(f_desc))
        elif op == 0xB5:  # putfield
            st.pop(); st.pop()
        elif op in (0xB6, 0xB7, 0xB8, 0xB9):  # invoke*
            _, _, m_desc = cf.cp_ref(args[0])
            ret_desc, params = parse_method_descriptor(m_desc)
            for _ in params:
                st.pop()
            if op != 0xB8:  # non-static pops 'this'
                st.pop()
            if ret_desc != "V":
                st.append(desc_to_kind(ret_desc))
        elif op == 0xBB:  # new
            st.append("L")
        elif op in (0xBC, 0xBD):  # newarray, anewarray
            st.pop(); st.append("L")
        elif op == 0xBE:  # arraylength
            st.pop(); st.append("I")
        elif op == 0xBF:  # athrow
            st.pop()
            fallthrough = False
        elif op == 0xC0:  # checkcast
            pass
        elif op == 0xC1:  # instanceof
            st.pop(); st.append("I")
        elif op in (0xC2, 0xC3):  # monitorenter, monitorexit
            st.pop()
        else:
            raise ValueError(f"Unhandled stack simulation op 0x{op:02x}")

        if fallthrough and idx + 1 < len(insns):
            next_pc = insns[idx + 1][0]
            push_target(next_pc, tuple(st))

    return stack_at


ATYPE_TO_DESC = {
    4: "[Z",
    5: "[C",
    6: "[F",
    7: "[D",
    8: "[B",
    9: "[S",
    10: "[I",
    11: "[J",
}


def get_field_opcodes(desc: str) -> tuple[int, int, int, int]:
    # Returns (iget_op, iput_op, sget_op, sput_op)
    if desc.startswith("L") or desc.startswith("["):
        return (0x54, 0x5B, 0x62, 0x69)
    if desc in ("J", "D"):
        return (0x53, 0x5A, 0x61, 0x68)
    if desc == "Z":
        return (0x55, 0x5C, 0x63, 0x6A)
    if desc == "B":
        return (0x56, 0x5D, 0x64, 0x6B)
    if desc == "C":
        return (0x57, 0x5E, 0x65, 0x6C)
    if desc == "S":
        return (0x58, 0x5F, 0x66, 0x6D)
    return (0x52, 0x59, 0x60, 0x67)


class DexCompiler:
    def __init__(self, class_files: list[ClassFile]):
        self.class_files = class_files
        self.class_map = {cf.this_class: cf for cf in class_files}
        self.private_methods: set[tuple[str, str, str]] = set()
        for cf in class_files:
            for m in cf.methods:
                if (m["access_flags"] & 0x0002) != 0:
                    self.private_methods.add((cf.this_class, m["name"], m["desc"]))

        self.string_set: set[str] = {"V", "Z", "B", "S", "C", "I", "J", "F", "D", "Ljava/lang/Object;"}
        self.type_set: set[str] = {"V", "Z", "B", "S", "C", "I", "J", "F", "D", "Ljava/lang/Object;"}
        self.proto_set: set[tuple[str, tuple[str, ...]]] = set()
        self.field_set: set[tuple[str, str, str]] = set()  # (class_desc, field_type_desc, field_name)
        self.method_set: set[tuple[str, str, tuple[str, tuple[str, ...]]]] = set()  # (class_desc, name, (ret, params))

        self.collect_symbols()
        self.finalize_pools()

    def add_type(self, desc: str) -> None:
        self.type_set.add(desc)
        self.string_set.add(desc)

    def add_proto(self, desc: str) -> tuple[str, tuple[str, ...]]:
        ret, params = parse_method_descriptor(desc)
        self.add_type(ret)
        for p in params:
            self.add_type(p)
        shorty = make_shorty(ret, params)
        self.string_set.add(shorty)
        sig = (ret, params)
        self.proto_set.add(sig)
        return sig

    def add_field(self, cls_desc: str, name: str, f_desc: str) -> tuple[str, str, str]:
        self.add_type(cls_desc)
        self.add_type(f_desc)
        self.string_set.add(name)
        key = (cls_desc, f_desc, name)
        self.field_set.add(key)
        return key

    def add_method(self, cls_desc: str, name: str, m_desc: str) -> tuple[str, str, tuple[str, tuple[str, ...]]]:
        self.add_type(cls_desc)
        self.string_set.add(name)
        sig = self.add_proto(m_desc)
        key = (cls_desc, name, sig)
        self.method_set.add(key)
        return key

    def collect_symbols(self) -> None:
        for cf in self.class_files:
            self.add_type(cf.this_class)
            if cf.super_class:
                self.add_type(cf.super_class)
            for iface in cf.interfaces:
                self.add_type(iface)
            if cf.source_file:
                self.string_set.add(cf.source_file)

            for f in cf.fields:
                self.add_field(cf.this_class, f["name"], f["desc"])

            for m in cf.methods:
                self.add_method(cf.this_class, m["name"], m["desc"])
                anns = m["attrs"].get("RuntimeVisibleAnnotations", [])
                for ann_desc in anns:
                    self.add_type(ann_desc)

                code_attr = m["attrs"].get("Code")
                if not code_attr:
                    continue
                for _, _, _, catch_desc in code_attr["exceptions"]:
                    if catch_desc:
                        self.add_type(catch_desc)

                insns = decode_jvm_instructions(cf, code_attr["code"])
                for _, op, args in insns:
                    if op in (0x12, 0x13):  # ldc, ldc_w
                        cp_entry = cf.cp[args[0]]
                        if cp_entry[0] == "String":
                            s_val = cf.cp_utf8(cp_entry[1])
                            self.string_set.add(s_val)
                        elif cp_entry[0] == "Class":
                            c_desc = cf.cp_class_desc(args[0])
                            self.add_type(c_desc)
                    elif op in (0xB2, 0xB3, 0xB4, 0xB5):  # field ops
                        c_desc, f_name, f_desc = cf.cp_ref(args[0])
                        self.add_field(c_desc, f_name, f_desc)
                    elif op in (0xB6, 0xB7, 0xB8, 0xB9):  # method ops
                        c_desc, m_name, m_desc = cf.cp_ref(args[0])
                        self.add_method(c_desc, m_name, m_desc)
                    elif op in (0xBB, 0xC0, 0xC1):  # new, checkcast, instanceof
                        c_desc = cf.cp_class_desc(args[0])
                        self.add_type(c_desc)
                    elif op == 0xBC:  # newarray
                        self.add_type(ATYPE_TO_DESC[args[0]])
                    elif op == 0xBD:  # anewarray
                        elem_desc = cf.cp_class_desc(args[0])
                        self.add_type("[" + elem_desc)

    def finalize_pools(self) -> None:
        self.strings = sorted(self.string_set, key=mutf8_sort_key)
        self.s_idx = {s: i for i, s in enumerate(self.strings)}

        self.type_descs = sorted(self.type_set, key=lambda d: self.s_idx[d])
        self.t_idx = {d: i for i, d in enumerate(self.type_descs)}

        self.protos = sorted(
            [(make_shorty(ret, params), ret, params) for ret, params in self.proto_set],
            key=lambda p: (self.t_idx[p[1]], tuple(self.t_idx[x] for x in p[2])),
        )
        self.p_idx = {(p[1], p[2]): i for i, p in enumerate(self.protos)}

        # DEX field_id sorting: (class_idx, name_idx, type_idx)
        self.fields = sorted(
            self.field_set,
            key=lambda f: (self.t_idx[f[0]], self.s_idx[f[2]], self.t_idx[f[1]]),
        )
        self.f_idx = {f: i for i, f in enumerate(self.fields)}

        # DEX method_id sorting: (class_idx, name_idx, proto_idx)
        self.methods = sorted(
            self.method_set,
            key=lambda m: (self.t_idx[m[0]], self.s_idx[m[1]], self.p_idx[m[2]]),
        )
        self.m_idx = {m: i for i, m in enumerate(self.methods)}

        # Topological sort of class_defs so superclasses and interfaces precede subclasses
        visited: set[str] = set()
        ordered_cfs: list[ClassFile] = []

        def visit(cls_desc: str) -> None:
            if cls_desc in visited or cls_desc not in self.class_map:
                return
            visited.add(cls_desc)
            cf = self.class_map[cls_desc]
            if cf.super_class:
                visit(cf.super_class)
            for iface in cf.interfaces:
                visit(iface)
            ordered_cfs.append(cf)

        for cf in sorted(self.class_files, key=lambda c: self.t_idx[c.this_class]):
            visit(cf.this_class)
        self.ordered_class_files = ordered_cfs

    @staticmethod
    def emit_move_from16(dst_reg: int, src_reg: int, kind: str) -> bytes:
        assert 0 <= dst_reg <= 255 and 0 <= src_reg <= 65535
        if dst_reg == src_reg:
            return b""
        op = {"I": 0x02, "J": 0x05, "L": 0x08}[kind]
        return struct.pack("<BBH", op, dst_reg, src_reg)

    def compile_method_code(self, cf: ClassFile, m: dict) -> bytes:
        code_attr = m["attrs"]["Code"]
        max_stack = code_attr["max_stack"]
        max_locals = code_attr["max_locals"]
        exceptions = code_attr["exceptions"]
        insns = decode_jvm_instructions(cf, code_attr["code"])
        stack_at = simulate_stack_types(cf, insns, exceptions)

        is_static = (m["access_flags"] & 0x0008) != 0
        _, param_descs = parse_method_descriptor(m["desc"])

        param_kinds: list[tuple[int, str]] = []  # (local_slot_offset, kind)
        cur_slot = 0
        if not is_static:
            param_kinds.append((cur_slot, "L"))
            cur_slot += 1
        for p_desc in param_descs:
            param_kinds.append((cur_slot, desc_to_kind(p_desc)))
            cur_slot += desc_word_size(p_desc)
        ins_size = cur_slot

        SCRATCH_REGS = 10  # v0..v9 reserved for low-register staging & invoke arguments
        local_base = SCRATCH_REGS
        stack_base = local_base + max(max_locals, ins_size)
        in_param_base = stack_base + 2 * max_stack
        registers_size = in_param_base + ins_size
        assert registers_size <= 255, f"Method register frame too large: {registers_size}"

        def lreg(slot: int) -> int:
            return local_base + slot

        def sreg(depth: int) -> int:
            return stack_base + 2 * depth

        handler_pcs = {h_pc for _, _, h_pc, _ in exceptions}
        outs_size = 0

        # Build symbolic Dalvik items: bytes or ("BRANCH16", op_byte, reg_byte, target_pc) or ("GOTO16", target_pc)
        items: list = []

        # Prologue: copy incoming parameters from v[in_param_base..] to v[local_base..]
        for slot_off, kind in param_kinds:
            items.append(self.emit_move_from16(lreg(slot_off), in_param_base + slot_off, kind))

        for pc, op, args in insns:
            items.append(("PC_LABEL", pc))
            if pc not in stack_at:
                # Unreachable dead code after return/athrow/goto
                continue

            st = list(stack_at[pc])
            depth = len(st)

            if pc in handler_pcs:
                # Exception handler entry: Dalvik places caught exception via move-exception into stack[0]
                assert depth == 1 and st[0] == "L"
                items.append(struct.pack("<BB", 0x0D, sreg(0)))

            if op == 0x01:  # aconst_null
                items.append(struct.pack("<BBh", 0x13, sreg(depth), 0))
            elif op in (0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08):  # iconst_m1..5
                val = op - 3
                items.append(struct.pack("<BBh", 0x13, sreg(depth), val))
            elif op in (0x09, 0x0A):  # lconst_0, lconst_1
                val = op - 0x09
                items.append(struct.pack("<BBh", 0x16, sreg(depth), val))
            elif op in (0x10, 0x11):  # bipush, sipush
                items.append(struct.pack("<BBh", 0x13, sreg(depth), args[0]))
            elif op in (0x12, 0x13):  # ldc, ldc_w
                cp_entry = cf.cp[args[0]]
                if cp_entry[0] == "Integer":
                    val = cp_entry[1]
                    if -32768 <= val <= 32767:
                        items.append(struct.pack("<BBh", 0x13, sreg(depth), val))
                    else:
                        items.append(struct.pack("<BBi", 0x14, sreg(depth), val))
                elif cp_entry[0] == "String":
                    s_val = cf.cp_utf8(cp_entry[1])
                    sid = self.s_idx[s_val]
                    items.append(struct.pack("<BBH", 0x1A, sreg(depth), sid))
                elif cp_entry[0] == "Class":
                    c_desc = cf.cp_class_desc(args[0])
                    tid = self.t_idx[c_desc]
                    items.append(struct.pack("<BBH", 0x1C, sreg(depth), tid))
                else:
                    raise ValueError(f"Unsupported ldc entry: {cp_entry}")
            elif op == 0x14:  # ldc2_w (Long)
                val = cf.cp[args[0]][1]
                if -32768 <= val <= 32767:
                    items.append(struct.pack("<BBh", 0x16, sreg(depth), val))
                else:
                    items.append(struct.pack("<BBq", 0x18, sreg(depth), val))
            elif op in (0x15, 0x1A, 0x1B, 0x1C, 0x1D):  # iload*
                slot = args[0] if op == 0x15 else (op - 0x1A)
                items.append(self.emit_move_from16(sreg(depth), lreg(slot), "I"))
            elif op in (0x16, 0x1E, 0x1F, 0x20, 0x21):  # lload*
                slot = args[0] if op == 0x16 else (op - 0x1E)
                items.append(self.emit_move_from16(sreg(depth), lreg(slot), "J"))
            elif op in (0x19, 0x2A, 0x2B, 0x2C, 0x2D):  # aload*
                slot = args[0] if op == 0x19 else (op - 0x2A)
                items.append(self.emit_move_from16(sreg(depth), lreg(slot), "L"))
            elif op in (0x36, 0x3B, 0x3C, 0x3D, 0x3E):  # istore*
                slot = args[0] if op == 0x36 else (op - 0x3B)
                items.append(self.emit_move_from16(lreg(slot), sreg(depth - 1), "I"))
            elif op in (0x37, 0x3F, 0x40, 0x41, 0x42):  # lstore*
                slot = args[0] if op == 0x37 else (op - 0x3F)
                items.append(self.emit_move_from16(lreg(slot), sreg(depth - 1), "J"))
            elif op in (0x3A, 0x4B, 0x4C, 0x4D, 0x4E):  # astore*
                slot = args[0] if op == 0x3A else (op - 0x4B)
                items.append(self.emit_move_from16(lreg(slot), sreg(depth - 1), "L"))
            elif op == 0x32:  # aaload
                # stack: ..., arr(depth-2), idx(depth-1) -> val(depth-2)
                items.append(struct.pack("<BBBB", 0x46, sreg(depth - 2), sreg(depth - 2), sreg(depth - 1)))
            elif op == 0x33:  # baload
                items.append(struct.pack("<BBBB", 0x48, sreg(depth - 2), sreg(depth - 2), sreg(depth - 1)))
            elif op == 0x53:  # aastore
                # stack: ..., arr(depth-3), idx(depth-2), val(depth-1)
                items.append(struct.pack("<BBBB", 0x4D, sreg(depth - 1), sreg(depth - 3), sreg(depth - 2)))
            elif op == 0x54:  # bastore
                items.append(struct.pack("<BBBB", 0x4F, sreg(depth - 1), sreg(depth - 3), sreg(depth - 2)))
            elif op == 0x57:  # pop
                pass
            elif op == 0x59:  # dup
                top_kind = st[-1]
                items.append(self.emit_move_from16(sreg(depth), sreg(depth - 1), top_kind))
            elif op in (0x60, 0x64, 0x7E, 0x80):  # iadd, isub, iand, ior
                dop = {0x60: 0x90, 0x64: 0x91, 0x7E: 0x95, 0x80: 0x96}[op]
                items.append(struct.pack("<BBBB", dop, sreg(depth - 2), sreg(depth - 2), sreg(depth - 1)))
            elif op in (0x61, 0x65, 0x6D):  # ladd, lsub, ldiv
                dop = {0x61: 0x9B, 0x65: 0x9C, 0x6D: 0x9E}[op]
                items.append(struct.pack("<BBBB", dop, sreg(depth - 2), sreg(depth - 2), sreg(depth - 1)))
            elif op == 0x84:  # iinc
                slot, delta = args
                items.append(struct.pack("<BBBb", 0xD8, lreg(slot), lreg(slot), delta))
            elif op == 0x85:  # i2l
                items.append(self.emit_move_from16(0, sreg(depth - 1), "I"))
                items.append(struct.pack("<BB", 0x81, 0x00))  # int-to-long v0, v0
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "J"))
            elif op == 0x88:  # l2i
                items.append(self.emit_move_from16(0, sreg(depth - 1), "J"))
                items.append(struct.pack("<BB", 0x84, 0x00))  # long-to-int v0, v0
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "I"))
            elif op == 0x94:  # lcmp
                items.append(struct.pack("<BBBB", 0x31, sreg(depth - 2), sreg(depth - 2), sreg(depth - 1)))
            elif op in (0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0xC6, 0xC7):  # if<cond>, ifnull, ifnonnull
                dop = {
                    0x99: 0x38, 0x9A: 0x39, 0x9B: 0x3A, 0x9C: 0x3B, 0x9D: 0x3C, 0x9E: 0x3D,
                    0xC6: 0x38, 0xC7: 0x39,
                }[op]
                items.append(("BRANCH16", dop, sreg(depth - 1), args[0]))
            elif op in (0x9F, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6):  # if_icmp*, if_acmp*
                k = st[-1]
                items.append(self.emit_move_from16(0, sreg(depth - 2), k))
                items.append(self.emit_move_from16(1, sreg(depth - 1), k))
                dop = {
                    0x9F: 0x32, 0xA0: 0x33, 0xA1: 0x34, 0xA2: 0x35, 0xA3: 0x36, 0xA4: 0x37,
                    0xA5: 0x32, 0xA6: 0x33,
                }[op]
                items.append(("BRANCH16", dop, (1 << 4) | 0, args[0]))
            elif op == 0xA7:  # goto
                items.append(("GOTO16", args[0]))
            elif op == 0xAC:  # ireturn
                items.append(struct.pack("<BB", 0x0F, sreg(depth - 1)))
            elif op == 0xAD:  # lreturn
                items.append(struct.pack("<BB", 0x10, sreg(depth - 1)))
            elif op == 0xB0:  # areturn
                items.append(struct.pack("<BB", 0x11, sreg(depth - 1)))
            elif op == 0xB1:  # return
                items.append(struct.pack("<BB", 0x0E, 0))
            elif op == 0xB2:  # getstatic
                c_desc, f_name, f_desc = cf.cp_ref(args[0])
                fid = self.f_idx[(c_desc, f_desc, f_name)]
                _, _, sget_op, _ = get_field_opcodes(f_desc)
                items.append(struct.pack("<BBH", sget_op, sreg(depth), fid))
            elif op == 0xB3:  # putstatic
                c_desc, f_name, f_desc = cf.cp_ref(args[0])
                fid = self.f_idx[(c_desc, f_desc, f_name)]
                _, _, _, sput_op = get_field_opcodes(f_desc)
                items.append(struct.pack("<BBH", sput_op, sreg(depth - 1), fid))
            elif op == 0xB4:  # getfield
                c_desc, f_name, f_desc = cf.cp_ref(args[0])
                fid = self.f_idx[(c_desc, f_desc, f_name)]
                iget_op, _, _, _ = get_field_opcodes(f_desc)
                f_kind = desc_to_kind(f_desc)
                items.append(self.emit_move_from16(2, sreg(depth - 1), "L"))
                items.append(struct.pack("<BBH", iget_op, (2 << 4) | 0, fid))
                items.append(self.emit_move_from16(sreg(depth - 1), 0, f_kind))
            elif op == 0xB5:  # putfield
                c_desc, f_name, f_desc = cf.cp_ref(args[0])
                fid = self.f_idx[(c_desc, f_desc, f_name)]
                _, iput_op, _, _ = get_field_opcodes(f_desc)
                f_kind = desc_to_kind(f_desc)
                items.append(self.emit_move_from16(2, sreg(depth - 2), "L"))
                items.append(self.emit_move_from16(0, sreg(depth - 1), f_kind))
                items.append(struct.pack("<BBH", iput_op, (2 << 4) | 0, fid))
            elif op in (0xB6, 0xB7, 0xB8, 0xB9):  # invokevirtual, invokespecial, invokestatic, invokeinterface
                c_desc, m_name, m_desc = cf.cp_ref(args[0])
                ret_desc, p_descs = parse_method_descriptor(m_desc)
                mid = self.m_idx[(c_desc, m_name, (ret_desc, p_descs))]

                call_Static = (op == 0xB8)
                arg_descs = list(p_descs) if call_Static else ([c_desc] + list(p_descs))
                num_stack_items = len(arg_descs)
                first_stack_depth = depth - num_stack_items

                # Stage arguments sequentially into v0..v[argc-1]
                cur_arg_reg = 0
                reg_list = []
                for i, a_desc in enumerate(arg_descs):
                    a_kind = desc_to_kind(a_desc)
                    src_r = sreg(first_stack_depth + i)
                    items.append(self.emit_move_from16(cur_arg_reg, src_r, a_kind))
                    reg_list.append(cur_arg_reg)
                    if a_kind == "J":
                        reg_list.append(cur_arg_reg + 1)
                        cur_arg_reg += 2
                    else:
                        cur_arg_reg += 1

                argc = cur_arg_reg
                outs_size = max(outs_size, argc)

                # Determine Dalvik invoke kind:
                # 0: virtual, 1: super, 2: direct, 3: static, 4: interface
                if op == 0xB8:
                    inv_kind = 3  # static
                elif op == 0xB9:
                    inv_kind = 4  # interface
                elif op == 0xB7:
                    if m_name == "<init>" or (c_desc, m_name, m_desc) in self.private_methods:
                        inv_kind = 2  # direct
                    elif c_desc != cf.this_class:
                        inv_kind = 1  # super
                    else:
                        inv_kind = 2  # direct
                else:  # 0xB6 invokevirtual
                    if (c_desc, m_name, m_desc) in self.private_methods:
                        inv_kind = 2  # direct (for any private method call)
                    else:
                        inv_kind = 0  # virtual

                if argc <= 5:
                    op_35c = (0x6E, 0x6F, 0x70, 0x71, 0x72)[inv_kind]
                    padded = (reg_list + [0, 0, 0, 0, 0])[:5]
                    b1 = ((argc & 0xF) << 4) | (padded[4] & 0xF)
                    cdef = (
                        (padded[0] & 0xF)
                        | ((padded[1] & 0xF) << 4)
                        | ((padded[2] & 0xF) << 8)
                        | ((padded[3] & 0xF) << 12)
                    )
                    items.append(struct.pack("<BBHH", op_35c, b1, mid, cdef))
                else:
                    op_3rc = (0x74, 0x75, 0x76, 0x77, 0x78)[inv_kind]
                    items.append(struct.pack("<BBHH", op_3rc, argc, mid, 0))

                if ret_desc != "V":
                    r_kind = desc_to_kind(ret_desc)
                    mv_res_op = {"I": 0x0A, "J": 0x0B, "L": 0x0C}[r_kind]
                    items.append(struct.pack("<BB", mv_res_op, sreg(first_stack_depth)))
            elif op == 0xBB:  # new
                c_desc = cf.cp_class_desc(args[0])
                tid = self.t_idx[c_desc]
                items.append(struct.pack("<BBH", 0x22, sreg(depth), tid))
            elif op == 0xBC:  # newarray
                arr_desc = ATYPE_TO_DESC[args[0]]
                tid = self.t_idx[arr_desc]
                items.append(self.emit_move_from16(0, sreg(depth - 1), "I"))
                items.append(struct.pack("<BBH", 0x23, 0x00, tid))
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "L"))
            elif op == 0xBD:  # anewarray
                elem_desc = cf.cp_class_desc(args[0])
                tid = self.t_idx["[" + elem_desc]
                items.append(self.emit_move_from16(0, sreg(depth - 1), "I"))
                items.append(struct.pack("<BBH", 0x23, 0x00, tid))
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "L"))
            elif op == 0xBE:  # arraylength
                items.append(self.emit_move_from16(0, sreg(depth - 1), "L"))
                items.append(struct.pack("<BB", 0x21, 0x00))
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "I"))
            elif op == 0xBF:  # athrow
                items.append(struct.pack("<BB", 0x27, sreg(depth - 1)))
            elif op == 0xC0:  # checkcast
                c_desc = cf.cp_class_desc(args[0])
                tid = self.t_idx[c_desc]
                items.append(struct.pack("<BBH", 0x1F, sreg(depth - 1), tid))
            elif op == 0xC1:  # instanceof
                c_desc = cf.cp_class_desc(args[0])
                tid = self.t_idx[c_desc]
                items.append(self.emit_move_from16(0, sreg(depth - 1), "L"))
                items.append(struct.pack("<BBH", 0x20, 0x00, tid))
                items.append(self.emit_move_from16(sreg(depth - 1), 0, "I"))
            elif op == 0xC2:  # monitorenter
                items.append(struct.pack("<BB", 0x1D, sreg(depth - 1)))
            elif op == 0xC3:  # monitorexit
                items.append(struct.pack("<BB", 0x1E, sreg(depth - 1)))

        # End label for exception ranges that end at len(code)
        items.append(("PC_LABEL", len(code_attr["code"])))

        # Pass 1: compute code unit offsets for every PC_LABEL
        pc_to_unit: dict[int, int] = {}
        cur_unit = 0
        for item in items:
            if isinstance(item, tuple) and item[0] == "PC_LABEL":
                pc_to_unit[item[1]] = cur_unit
            elif isinstance(item, tuple) and item[0] in ("BRANCH16", "GOTO16"):
                cur_unit += 2
            elif isinstance(item, (bytes, bytearray)):
                assert len(item) % 2 == 0
                cur_unit += len(item) // 2
            else:
                raise ValueError(f"Unexpected item: {item}")

        # Pass 2: assemble instruction bytes
        out_insns = bytearray()
        cur_unit = 0
        for item in items:
            if isinstance(item, tuple) and item[0] == "PC_LABEL":
                continue
            elif isinstance(item, tuple) and item[0] == "BRANCH16":
                _, dop, reg_byte, target_pc = item
                rel = pc_to_unit[target_pc] - cur_unit
                assert -32768 <= rel <= 32767 and rel != 0
                out_insns += struct.pack("<BBh", dop, reg_byte & 0xFF, rel)
                cur_unit += 2
            elif isinstance(item, tuple) and item[0] == "GOTO16":
                _, target_pc = item
                rel = pc_to_unit[target_pc] - cur_unit
                assert -32768 <= rel <= 32767 and rel != 0
                out_insns += struct.pack("<BBh", 0x29, 0, rel)
                cur_unit += 2
            else:
                out_insns += item
                cur_unit += len(item) // 2

        insns_size_units = len(out_insns) // 2

        # Encode tries and handlers if exceptions exist
        tries_blob, handlers_blob, tries_count = self.encode_exceptions(exceptions, pc_to_unit)

        hdr = struct.pack(
            "<HHHHII",
            registers_size,
            ins_size,
            outs_size,
            tries_count,
            0,  # debug_info_off
            insns_size_units,
        )
        body = bytearray(hdr + out_insns)
        if tries_count > 0:
            if insns_size_units % 2 == 1:
                body += b"\x00\x00"
            body += tries_blob + handlers_blob
        while len(body) % 4 != 0:
            body.append(0)
        return bytes(body)

    def encode_exceptions(self, exceptions: list, pc_to_unit: dict[int, int]) -> tuple[bytes, bytes, int]:
        if not exceptions:
            return b"", b"", 0

        # Convert JVM exception table into non-overlapping unit intervals
        raw_entries = []
        boundaries = set()
        for start_pc, end_pc, handler_pc, catch_desc in exceptions:
            s_u = pc_to_unit[start_pc]
            e_u = pc_to_unit[end_pc]
            h_u = pc_to_unit[handler_pc]
            # Skip synthetic self-covering monitor-exit ranges if s_u >= e_u or h_u == s_u
            if s_u >= e_u or h_u == s_u:
                continue
            boundaries.add(s_u)
            boundaries.add(e_u)
            raw_entries.append((s_u, e_u, h_u, catch_desc))

        if not raw_entries:
            return b"", b"", 0

        sorted_pts = sorted(boundaries)
        elementary: list[tuple[int, int, tuple[tuple[str | None, int], ...]]] = []
        for i in range(len(sorted_pts) - 1):
            a, b = sorted_pts[i], sorted_pts[i + 1]
            if a >= b:
                continue
            handlers_for_seg: list[tuple[str | None, int]] = []
            seen_types: set[str | None] = set()
            for s_u, e_u, h_u, catch_desc in raw_entries:
                if s_u <= a and b <= e_u:
                    if catch_desc not in seen_types:
                        seen_types.add(catch_desc)
                        handlers_for_seg.append((catch_desc, h_u))
                    if catch_desc is None:
                        # Catch-all reached; subsequent handlers in this range are unreachable
                        break
            if handlers_for_seg:
                key = tuple(handlers_for_seg)
                if elementary and elementary[-1][1] == a and elementary[-1][2] == key and (elementary[-1][1] - elementary[-1][0]) + (b - a) <= 65535:
                    prev_a, _, _ = elementary.pop()
                    elementary.append((prev_a, b, key))
                else:
                    elementary.append((a, b, key))

        if not elementary:
            return b"", b"", 0

        unique_handler_lists: list[tuple[tuple[str | None, int], ...]] = []
        for _, _, h_list in elementary:
            if h_list not in unique_handler_lists:
                unique_handler_lists.append(h_list)

        handlers_buf = bytearray(uleb128(len(unique_handler_lists)))
        h_list_offsets: dict[tuple[tuple[str | None, int], ...], int] = {}
        for h_list in unique_handler_lists:
            h_list_offsets[h_list] = len(handlers_buf)
            has_catch_all = any(c_desc is None for c_desc, _ in h_list)
            typed_pairs = [(c_desc, h_u) for c_desc, h_u in h_list if c_desc is not None]
            catch_all_addr = next((h_u for c_desc, h_u in h_list if c_desc is None), None)
            size_val = -len(typed_pairs) if has_catch_all else len(typed_pairs)
            handlers_buf += sleb128(size_val)
            for c_desc, h_u in typed_pairs:
                handlers_buf += uleb128(self.t_idx[c_desc]) + uleb128(h_u)
            if has_catch_all:
                handlers_buf += uleb128(catch_all_addr)

        tries_buf = bytearray()
        for a, b, h_list in elementary:
            tries_buf += struct.pack("<IHH", a, b - a, h_list_offsets[h_list])

        return bytes(tries_buf), bytes(handlers_buf), len(elementary)

    def build_dex(self) -> bytes:
        header_size = 0x70
        string_ids_off = header_size
        type_ids_off = string_ids_off + 4 * len(self.strings)
        proto_ids_off = type_ids_off + 4 * len(self.type_descs)
        field_ids_off = proto_ids_off + 12 * len(self.protos)
        method_ids_off = field_ids_off + 8 * len(self.fields)
        class_defs_off = method_ids_off + 8 * len(self.methods)
        data_off = class_defs_off + 32 * len(self.ordered_class_files)

        data_buf = bytearray()

        def cur_off() -> int:
            return data_off + len(data_buf)

        def align4() -> None:
            while cur_off() % 4 != 0:
                data_buf.append(0)

        # 1) TYPE_TYPE_LIST (0x1001): proto parameter type lists + class interfaces type lists
        unique_type_lists: list[tuple[str, ...]] = []
        type_list_offs: dict[tuple[str, ...], int] = {}

        for _, _, params in self.protos:
            if params and params not in type_list_offs:
                type_list_offs[params] = 0
                unique_type_lists.append(params)
        for cf in self.ordered_class_files:
            ifaces = tuple(cf.interfaces)
            if ifaces and ifaces not in type_list_offs:
                type_list_offs[ifaces] = 0
                unique_type_lists.append(ifaces)

        align4()
        type_list_sec_off = cur_off()
        for t_list in unique_type_lists:
            align4()
            type_list_offs[t_list] = cur_off()
            data_buf += struct.pack("<I", len(t_list))
            for t_desc in t_list:
                data_buf += struct.pack("<H", self.t_idx[t_desc])

        # 2) TYPE_ANNOTATION_SET_ITEM (0x1003) & TYPE_ANNOTATIONS_DIRECTORY_ITEM (0x2006)
        # Check if any methods have RuntimeVisibleAnnotations (e.g. @JavascriptInterface)
        js_ann_desc = "Landroid/webkit/JavascriptInterface;"
        has_js_annotations = any(
            js_ann_desc in m["attrs"].get("RuntimeVisibleAnnotations", [])
            for cf in self.ordered_class_files
            for m in cf.methods
        )

        # Reserve space or emit annotation_item first? In DEX map_list, map entries must be ordered by offset!
        # Let's emit sections in strictly ascending offset order:
        # - 0x1001 TYPE_TYPE_LIST
        # - 0x1003 TYPE_ANNOTATION_SET_ITEM
        # - 0x2001 TYPE_CODE_ITEM
        # - 0x2002 TYPE_STRING_DATA_ITEM
        # - 0x2004 TYPE_ANNOTATION_ITEM
        # - 0x2006 TYPE_ANNOTATIONS_DIRECTORY_ITEM
        # - 0x2000 TYPE_CLASS_DATA_ITEM
        # - 0x1000 TYPE_MAP_LIST

        # Wait: annotation_set_item needs the offset of annotation_item, so let's put 0x2004 BEFORE 0x1003!
        # DEX allows any ordering of data section items as long as map_list entries are sorted by ascending offset!
        ann_item_sec_off = 0
        ann_set_sec_off = 0
        ann_dir_sec_off = 0
        ann_item_count = 0
        ann_set_count = 0
        ann_dir_count = 0
        class_ann_dir_offs: dict[str, int] = {}

        if has_js_annotations:
            ann_item_sec_off = cur_off()
            js_ann_item_off = cur_off()
            # VISIBILITY_RUNTIME (0x01) + encoded_annotation(type_idx, size=0)
            data_buf += b"\x01" + uleb128(self.t_idx[js_ann_desc]) + b"\x00"
            ann_item_count = 1

            align4()
            ann_set_sec_off = cur_off()
            js_ann_set_off = cur_off()
            data_buf += struct.pack("<II", 1, js_ann_item_off)
            ann_set_count = 1

            align4()
            ann_dir_sec_off = cur_off()
            for cf in self.ordered_class_files:
                annotated_m_ids = []
                for m in cf.methods:
                    if js_ann_desc in m["attrs"].get("RuntimeVisibleAnnotations", []):
                        sig = parse_method_descriptor(m["desc"])
                        mid = self.m_idx[(cf.this_class, m["name"], sig)]
                        annotated_m_ids.append(mid)
                if annotated_m_ids:
                    annotated_m_ids.sort()
                    align4()
                    class_ann_dir_offs[cf.this_class] = cur_off()
                    data_buf += struct.pack("<IIII", 0, 0, len(annotated_m_ids), 0)
                    for mid in annotated_m_ids:
                        data_buf += struct.pack("<II", mid, js_ann_set_off)
                    ann_dir_count += 1

        # 3) TYPE_CODE_ITEM (0x2001)
        align4()
        code_sec_off = cur_off()
        code_item_count = 0
        method_code_offs: dict[tuple[str, str, str], int] = {}
        for cf in self.ordered_class_files:
            for m in cf.methods:
                if "Code" in m["attrs"]:
                    align4()
                    c_off = cur_off()
                    code_blob = self.compile_method_code(cf, m)
                    data_buf += code_blob
                    method_code_offs[(cf.this_class, m["name"], m["desc"])] = c_off
                    code_item_count += 1

        # 4) TYPE_STRING_DATA_ITEM (0x2002)
        string_data_sec_off = cur_off()
        string_data_offs = []
        for s in self.strings:
            string_data_offs.append(cur_off())
            data_buf += encode_mutf8(s)

        # 5) TYPE_CLASS_DATA_ITEM (0x2000)
        class_data_sec_off = cur_off()
        class_data_count = 0
        class_data_offs: dict[str, int] = {}

        for cf in self.ordered_class_files:
            static_fields = []
            instance_fields = []
            for f in cf.fields:
                fid = self.f_idx[(cf.this_class, f["desc"], f["name"])]
                acc = f["access_flags"] & 0xDF1F
                if (acc & 0x0008) != 0:
                    static_fields.append((fid, acc))
                else:
                    instance_fields.append((fid, acc))
            static_fields.sort(key=lambda x: x[0])
            instance_fields.sort(key=lambda x: x[0])

            direct_methods = []
            virtual_methods = []
            for m in cf.methods:
                sig = parse_method_descriptor(m["desc"])
                mid = self.m_idx[(cf.this_class, m["name"], sig)]
                acc = m["access_flags"] & 0x1FFF
                if m["name"] in ("<init>", "<clinit>"):
                    acc |= 0x10000  # ACC_CONSTRUCTOR
                c_off = method_code_offs.get((cf.this_class, m["name"], m["desc"]), 0)
                if (acc & (0x0008 | 0x0002 | 0x10000)) != 0:
                    direct_methods.append((mid, acc, c_off))
                else:
                    virtual_methods.append((mid, acc, c_off))
            direct_methods.sort(key=lambda x: x[0])
            virtual_methods.sort(key=lambda x: x[0])

            if not (static_fields or instance_fields or direct_methods or virtual_methods):
                class_data_offs[cf.this_class] = 0
                continue

            class_data_offs[cf.this_class] = cur_off()
            class_data_count += 1
            data_buf += (
                uleb128(len(static_fields))
                + uleb128(len(instance_fields))
                + uleb128(len(direct_methods))
                + uleb128(len(virtual_methods))
            )
            prev = 0
            for fid, acc in static_fields:
                data_buf += uleb128(fid - prev) + uleb128(acc)
                prev = fid
            prev = 0
            for fid, acc in instance_fields:
                data_buf += uleb128(fid - prev) + uleb128(acc)
                prev = fid
            prev = 0
            for mid, acc, c_off in direct_methods:
                data_buf += uleb128(mid - prev) + uleb128(acc) + uleb128(c_off)
                prev = mid
            prev = 0
            for mid, acc, c_off in virtual_methods:
                data_buf += uleb128(mid - prev) + uleb128(acc) + uleb128(c_off)
                prev = mid

        # 6) TYPE_MAP_LIST (0x1000)
        align4()
        map_off = cur_off()
        map_entries = [
            (0x0000, 1, 0),
            (0x0001, len(self.strings), string_ids_off),
            (0x0002, len(self.type_descs), type_ids_off),
            (0x0003, len(self.protos), proto_ids_off),
            (0x0004, len(self.fields), field_ids_off),
            (0x0005, len(self.methods), method_ids_off),
            (0x0006, len(self.ordered_class_files), class_defs_off),
        ]
        if unique_type_lists:
            map_entries.append((0x1001, len(unique_type_lists), type_list_sec_off))
        if ann_item_count > 0:
            map_entries.append((0x2004, ann_item_count, ann_item_sec_off))
            map_entries.append((0x1003, ann_set_count, ann_set_sec_off))
            map_entries.append((0x2006, ann_dir_count, ann_dir_sec_off))
        map_entries.extend([
            (0x2001, code_item_count, code_sec_off),
            (0x2002, len(self.strings), string_data_sec_off),
            (0x2000, class_data_count, class_data_sec_off),
            (0x1000, 1, map_off),
        ])

        data_buf += struct.pack("<I", len(map_entries))
        for m_type, m_size, m_off in map_entries:
            data_buf += struct.pack("<HHII", m_type, 0, m_size, m_off)

        file_size = cur_off()
        data_size = len(data_buf)

        string_ids_blob = b"".join(struct.pack("<I", o) for o in string_data_offs)
        type_ids_blob = b"".join(struct.pack("<I", self.s_idx[d]) for d in self.type_descs)
        proto_ids_blob = b"".join(
            struct.pack("<III", self.s_idx[sh], self.t_idx[ret], type_list_offs.get(params, 0))
            for sh, ret, params in self.protos
        )
        field_ids_blob = b"".join(
            struct.pack("<HHI", self.t_idx[c], self.t_idx[t], self.s_idx[n]) for c, t, n in self.fields
        )
        method_ids_blob = b"".join(
            struct.pack("<HHI", self.t_idx[c], self.p_idx[sig], self.s_idx[n]) for c, n, sig in self.methods
        )

        class_defs_parts = []
        for cf in self.ordered_class_files:
            c_acc = cf.access_flags & ~0x0020  # Strip JVM ACC_SUPER (0x0020) for DEX
            sup_idx = self.t_idx[cf.super_class] if cf.super_class else 0xFFFFFFFF
            ifaces_off = type_list_offs.get(tuple(cf.interfaces), 0)
            sf_idx = self.s_idx[cf.source_file] if cf.source_file else 0xFFFFFFFF
            ann_off = class_ann_dir_offs.get(cf.this_class, 0)
            cd_off = class_data_offs.get(cf.this_class, 0)
            class_defs_parts.append(
                struct.pack(
                    "<IIIIIIII",
                    self.t_idx[cf.this_class],
                    c_acc,
                    sup_idx,
                    ifaces_off,
                    sf_idx,
                    ann_off,
                    cd_off,
                    0,  # static_values_off (initialized in <clinit> or default zero)
                )
            )
        class_defs_blob = b"".join(class_defs_parts)

        body_after_hdr = (
            string_ids_blob
            + type_ids_blob
            + proto_ids_blob
            + field_ids_blob
            + method_ids_blob
            + class_defs_blob
            + bytes(data_buf)
        )

        hdr_prefix = b"dex\n035\x00"
        hdr_tail = struct.pack(
            "<IIIIIIIIIIIIIIIIIIII",
            file_size,
            0x70,
            0x12345678,
            0,
            0,
            map_off,
            len(self.strings),
            string_ids_off,
            len(self.type_descs),
            type_ids_off,
            len(self.protos),
            proto_ids_off,
            len(self.fields),
            field_ids_off,
            len(self.methods),
            method_ids_off,
            len(self.ordered_class_files),
            class_defs_off,
            data_size,
            data_off,
        )

        sha1_digest = hashlib.sha1(hdr_tail + body_after_hdr).digest()
        adler = zlib.adler32(sha1_digest + hdr_tail + body_after_hdr) & 0xFFFFFFFF
        dex = hdr_prefix + struct.pack("<I", adler) + sha1_digest + hdr_tail + body_after_hdr
        assert len(dex) == file_size
        return dex


def verify_dex_binary(dex: bytes) -> None:
    assert dex[:8] == b"dex\n035\x00"
    adler_expected = struct.unpack_from("<I", dex, 8)[0]
    adler_actual = zlib.adler32(dex[12:]) & 0xFFFFFFFF
    assert adler_expected == adler_actual, "DEX Adler32 mismatch"

    sha1_expected = dex[12:32]
    sha1_actual = hashlib.sha1(dex[32:]).digest()
    assert sha1_expected == sha1_actual, "DEX SHA-1 mismatch"

    (
        file_size, hdr_size, endian, _, _, map_off,
        str_sz, str_off, type_sz, type_off, proto_sz, proto_off,
        field_sz, field_off, meth_sz, meth_off, cls_sz, cls_off,
        data_sz, data_off
    ) = struct.unpack_from("<IIIIIIIIIIIIIIIIIIII", dex, 32)

    assert file_size == len(dex)
    print(f"Verified DEX binary ({len(dex):,} bytes):")
    print(f"  - strings: {str_sz}, types: {type_sz}, protos: {proto_sz}, fields: {field_sz}, methods: {meth_sz}, classes: {cls_sz}")


def main() -> None:
    app_classes_dir = Path("/working_dir/c_d5225aa418a25b21/artifacts/file_generation/ttl=63d/intermediate/ob_real_build/app_classes")
    class_paths = sorted(app_classes_dir.rglob("*.class"))
    assert class_paths, f"No .class files found in {app_classes_dir}"
    cfs = [ClassFile(p.read_bytes()) for p in class_paths]
    compiler = DexCompiler(cfs)
    dex_bytes = compiler.build_dex()
    verify_dex_binary(dex_bytes)
    out_dex = app_classes_dir.parent / "classes.dex"
    out_dex.write_bytes(dex_bytes)
    print(f"Wrote {out_dex} ({len(dex_bytes):,} bytes) with {len(compiler.ordered_class_files)} classes.")


if __name__ == "__main__":
    main()
