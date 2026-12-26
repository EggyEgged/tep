use super::*;

// Tie the copy size to the capacity increment. A typed item always advances
// one slot, whereas a borrowed UTF-8 span occupies its length in bytes.
enum Push<'a> {
    Item(&'a Ty),
    Text(&'a str),
}

impl Emitter<'_> {
    // Emit stack slots once per invocation, even when the expression appears in a loop.
    pub(super) fn scratch(&mut self, ty: &str) -> String {
        let slot = format!("%scratch{}", self.id());
        let _ = writeln!(self.scratch, "  {slot} = alloca {ty}");
        slot
    }
    pub(super) fn stride(&self, t: &Ty) -> String {
        let word = self.word();
        let ty = self.ty(t);
        format!("ptrtoint (ptr getelementptr ({ty}, ptr null, i32 1) to {word})")
    }
    fn alloc_check(&mut self, ok: &str, span: Span) {
        let bad = self.reg(format!("icmp eq i32 {ok}, 0"));
        self.guard(&bad, span, "allocation failed");
    }
    pub(super) fn buffer(&mut self, t: &Ty, cap: &str, span: Span) -> String {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        let stride = self.stride(t.sequence_item().unwrap_or(&Ty::U8));
        let slot = self.scratch(&self.ty(t));
        self.declare(format!("{int_result} @tep_rt_buffer(ptr, {word}, {word})"));
        let ok = self.reg(format!(
            "call {int_result} @tep_rt_buffer(ptr {slot}, {word} {cap}, {word} {stride})"
        ));
        self.alloc_check(&ok, span);
        slot
    }
    pub(super) fn append(&mut self, slot: &str, source: &str, len: &str, stride: &str, span: Span) {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        self.declare(format!(
            "{int_result} @tep_rt_append(ptr, ptr, {word}, {word})"
        ));
        let ok = self.reg(format!(
            "call {int_result} @tep_rt_append(ptr {slot}, ptr {source}, {word} {len}, {word} {stride})"
        ));
        self.alloc_check(&ok, span)
    }
    // For the proven slice-to-Vec copy, a spare-capacity test lets LLVM
    // inline short extensions. The slow arm keeps the original checked
    // allocation, source lifetime and panic site.
    pub(super) fn extend_reserved(
        &mut self,
        buffer: &str,
        src: &str,
        count: &str,
        item: &Ty,
        span: Span,
    ) {
        let word = self.word();
        let stride = self.stride(item);
        let buf = self.ty(&Ty::string());
        let header = self.reg(format!("load {buf}, ptr {buffer}"));
        let len = self.reg(format!("extractvalue {buf} {header}, 1"));
        let cap = self.reg(format!("extractvalue {buf} {header}, 2"));
        let spare = self.reg(format!("sub {word} {cap}, {len}"));
        let fits = self.reg(format!("icmp ule {word} {count}, {spare}"));
        self.line(format!("  br i1 {fits}, label %copy, label %extend"));
        self.line("extend:");
        self.append(buffer, src, count, &stride, span);
        self.line("  br label %done");
        self.line("copy:");
        // count <= cap - len, and allocated extents fit in PTRDIFF_MAX.
        let bytes = self.reg(format!("mul {word} {count}, {stride}"));
        self.write_tail(buffer, src, item, &bytes, count, &len);
        self.line("  br label %done");
        self.line("done:");
    }
    // A buffer owns independent storage for cap elements. Reserve is the same
    // checked grow used by tep_rt_append and leaves len unchanged. Either
    // branch proves len + count fits. Reload data after a possible relocation.
    fn push(&mut self, buffer: &str, src: &str, input: Push<'_>, local: bool, span: Span) {
        let word = self.word();
        let int_result = self.runtime_result("i32");
        let buf = self.ty(&Ty::string());
        let (ty, count) = match input {
            Push::Item(ty) => (ty, "1"),
            Push::Text(len) => (&Ty::U8, len),
        };
        let stride = self.stride(ty);
        let bytes = match input {
            Push::Item(_) => stride.as_str(),
            Push::Text(len) => len,
        };
        let len_ptr = self.reg(format!("getelementptr {buf}, ptr {buffer}, i32 0, i32 1"));
        let cap_ptr = self.reg(format!("getelementptr {buf}, ptr {buffer}, i32 0, i32 2"));
        let len = self.reg(format!("load {word}, ptr {len_ptr}"));
        let cap = self.reg(format!("load {word}, ptr {cap_ptr}"));
        let spare = self.reg(format!("sub {word} {cap}, {len}"));
        let room = self.reg(format!("icmp ule {word} {count}, {spare}"));
        let id = self.id();
        self.line(format!("  br i1 {room}, label %push{id}, label %grow{id}"));
        self.line(format!("grow{id}:"));
        self.declare(format!("{int_result} @tep_rt_reserve(ptr, {word}, {word})"));
        // Passing the original header to reserve makes it escape, even on
        // the hot path. Growth only reads its fields and updates data/cap.
        // An indirect receiver already escapes. Keep its slow path small
        // enough to inline, as for variable-length text appends.
        let temporary = local.then(|| {
            let tmp = self.scratch(&buf);
            let before = self.reg(format!("load {buf}, ptr {buffer}"));
            self.line(format!("  store {buf} {before}, ptr {tmp}"));
            tmp
        });
        let tmp = temporary.as_deref().unwrap_or(buffer);
        let ok = self.reg(format!(
            "call {int_result} @tep_rt_reserve(ptr {tmp}, {word} {count}, {word} {stride})"
        ));
        self.alloc_check(&ok, span);
        if local {
            let after = self.reg(format!("load {buf}, ptr {tmp}"));
            self.line(format!("  store {buf} {after}, ptr {buffer}"));
        }
        self.line(format!("  br label %push{id}"));
        self.line(format!("push{id}:"));
        self.write_tail(buffer, src, ty, bytes, count, &len);
    }
    // Both the normal reserve path and the versioned loop prove that the
    // incoming elements fit. Publish their length only after the copy.
    pub(super) fn write_tail(
        &mut self,
        buffer: &str,
        src: &str,
        ty: &Ty,
        bytes: &str,
        count: &str,
        len: &str,
    ) {
        let word = self.word();
        let buf = self.ty(&Ty::string());
        let len_ptr = self.reg(format!("getelementptr {buf}, ptr {buffer}, i32 0, i32 1"));
        let data = self.reg(format!("load ptr, ptr {buffer}"));
        let dst = self.reg(format!(
            "getelementptr {}, ptr {data}, {word} {len}",
            self.ty(ty)
        ));
        // Preserve the byte copy of the independent input slot, including
        // padding. A zero stride consumes ownership without touching data.
        if self.optimize && *ty == Ty::U8 && count != "1" {
            // Two aligned-to-one word copies cover 4..8 bytes inclusively.
            // Only the writes may overlap, never the source and destination.
            let id = self.id();
            let tail = self.reg(format!("sub {word} {bytes}, 4"));
            let small = self.reg(format!("icmp ule {word} {tail}, 4"));
            self.line(format!("  br i1 {small}, label %tiny{id}, label %bulk{id}"));
            self.line(format!("tiny{id}:"));
            self.copy_bytes(&dst, src, "4");
            let last = self.reg(format!("getelementptr i8, ptr {dst}, {word} {tail}"));
            let from = self.reg(format!("getelementptr i8, ptr {src}, {word} {tail}"));
            self.copy_bytes(&last, &from, "4");
            self.line(format!("  br label %publish{id}"));
            self.line(format!("bulk{id}:"));
            self.copy_bytes(&dst, src, bytes);
            self.line(format!("  br label %publish{id}"));
            self.line(format!("publish{id}:"));
        } else {
            self.copy_bytes(&dst, src, bytes);
        }
        let next = self.reg(format!("add {word} {len}, {count}"));
        self.line(format!("  store {word} {next}, ptr {len_ptr}"));
    }
    pub(super) fn vec_literal(&mut self, t: &Ty, args: &[Local], span: Span) -> String {
        // A successful fresh allocation has room for all of the independent
        // slots. Keep its pointer in SSA, publishing length after the copies.
        let len = args.len().to_string();
        let slot = self.buffer(t, &len, span);
        let word = self.word();
        let ty = self.ty(t);
        let buf = self.reg(format!("load {ty}, ptr {slot}"));
        let data = self.reg(format!("extractvalue {ty} {buf}, 0"));
        let item = t.sequence_item().unwrap();
        let stride = self.stride(item);
        let elem = self.ty(item);
        for (i, id) in args.iter().enumerate() {
            let dst = self.reg(format!("getelementptr {elem}, ptr {data}, {word} {i}"));
            self.copy_bytes(&dst, &format!("%l{id}"), &stride);
        }
        self.reg(format!("insertvalue {ty} {buf}, {word} {len}, 1"))
    }
    pub(super) fn allocation(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &Builtin,
        args: &[Local],
        x: &str,
        span: Span,
    ) -> Result<String> {
        let int_arg = self.runtime_arg("i32");
        let int_result = self.runtime_result("i32");
        let word = self.word();
        let ty = self.ty(out);
        match op {
            Builtin::BoxNew => {
                let stride = self.stride(body.ty(args[0]));
                self.declare(format!("ptr @tep_rt_box(ptr, {word})"));
                let ptr = self.reg(format!(
                    "call ptr @tep_rt_box(ptr %l{}, {word} {stride})",
                    args[0]
                ));
                let bad = self.reg(format!("icmp eq ptr {ptr}, null"));
                self.guard(&bad, span, "allocation failed");
                return Ok(ptr);
            }
            Builtin::BufferNew => {
                let slot = self.buffer(out, x, span);
                // A successful fresh allocation is empty. Keep the runtime's
                // actual capacity, in particular for zero-sized elements.
                let buf = self.reg(format!("load {ty}, ptr {slot}"));
                return Ok(self.reg(format!("insertvalue {ty} {buf}, {word} 0, 1")));
            }
            Builtin::BufferClone => {
                let view = if *body.ty(args[0]) == Ty::text() {
                    x.to_owned()
                } else {
                    self.reg(format!("load {}, ptr {x}", self.ty(&Ty::text())))
                };
                let (ptr, len) = self.view(&view);
                let slot = self.buffer(out, &len, span);
                // The runtime checked len * stride while allocating an
                // independent destination. No second growth can be needed.
                let item = out.sequence_item().unwrap_or(&Ty::U8);
                let stride = self.stride(item);
                let bytes = self.reg(format!("mul {word} {len}, {stride}"));
                self.write_tail(&slot, &ptr, item, &bytes, &len, "0");
                return Ok(self.reg(format!("load {ty}, ptr {slot}")));
            }
            Builtin::TryPush | Builtin::Reserve(_) | Builtin::Insert | Builtin::Clear => {
                let Ty::Ref(_, buffer) = body.ty(args[0]) else {
                    bail!("expected buffer")
                };
                let item = buffer.sequence_item().unwrap_or(&Ty::U8);
                let stride = self.stride(item);
                let view = self.reg(format!("load {{ ptr, {word} }}, ptr {x}"));
                let (data, len) = self.view(&view);
                if *op == Builtin::Clear {
                    if !buffer.is_adt("String") {
                        self.drop_sequence(item, &data, &len);
                    }
                    let ptr = self.reg(format!(
                        "getelementptr {}, ptr {x}, i32 0, i32 1",
                        self.ty(buffer)
                    ));
                    self.line(format!("  store {word} 0, ptr {ptr}"));
                    return Ok("zeroinitializer".into());
                }
                let ok = if *op == Builtin::TryPush {
                    self.declare(format!(
                        "{int_result} @tep_rt_append(ptr, ptr, {word}, {word})"
                    ));
                    self.reg(format!(
                        "call {int_result} @tep_rt_append(ptr {x}, ptr %l{}, {word} 1, {word} {stride})",
                        args[1]
                    ))
                } else {
                    let count = self.load(body, args[1]);
                    if *op == Builtin::Insert {
                        let invalid = self.reg(format!("icmp ugt {word} {count}, {len}"));
                        self.guard(&invalid, span, "index out of bounds");
                        self.declare(format!(
                            "{int_result} @tep_rt_insert(ptr, {word}, ptr, {word})"
                        ));
                        self.reg(format!(
                            "call {int_result} @tep_rt_insert(ptr {x}, {word} {count}, ptr %l{}, {word} {stride})",
                            args[2]
                        ))
                    } else {
                        self.declare(format!("{int_result} @tep_rt_reserve(ptr, {word}, {word})"));
                        self.reg(format!(
                            "call {int_result} @tep_rt_reserve(ptr {x}, {word} {count}, {word} {stride})"
                        ))
                    }
                };
                if matches!(op, Builtin::Insert | Builtin::Reserve(false)) {
                    self.alloc_check(&ok, span);
                    return Ok("zeroinitializer".into());
                }
                let failed = self.reg(format!("icmp eq i32 {ok}, 0"));
                let mut error = self.reg(format!("insertvalue {ty} zeroinitializer, i8 1, 0"));
                if *op == Builtin::TryPush {
                    let value = self.load(body, args[1]);
                    error = self.reg(format!(
                        "insertvalue {ty} {error}, {} {value}, 2, 0, 1",
                        self.ty(item)
                    ));
                }
                return Ok(self.reg(format!(
                    "select i1 {failed}, {ty} {error}, {ty} zeroinitializer"
                )));
            }
            Builtin::Push => self.push(
                x,
                &format!("%l{}", args[1]),
                Push::Item(body.ty(args[1])),
                self.local_buffers.contains(&args[0]),
                span,
            ),
            Builtin::PushChar => {
                let ch = self.load(body, args[1]);
                self.declare(format!("{int_result} @tep_rt_push_char(ptr, {int_arg})"));
                let ok = self.reg(format!(
                    "call {int_result} @tep_rt_push_char(ptr {x}, {int_arg} {ch})"
                ));
                self.alloc_check(&ok, span)
            }
            Builtin::PushStr => {
                let text = self.load(body, args[1]);
                let (ptr, len) = self.view(&text);
                self.push(x, &ptr, Push::Text(&len), false, span)
            }
            Builtin::Capacity => {
                let p = self.reg(format!(
                    "getelementptr {}, ptr {x}, i32 0, i32 2",
                    self.ty(&Ty::string())
                ));
                return Ok(self.reg(format!("load {word}, ptr {p}")));
            }
            Builtin::VecIntoIterNew => {
                let buf = self.ty(&Ty::string());
                let data = self.reg(format!("extractvalue {buf} {x}, 0"));
                let len = self.reg(format!("extractvalue {buf} {x}, 1"));
                let cap = self.reg(format!("extractvalue {buf} {x}, 2"));
                let a = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {data}, 0"));
                let b = self.reg(format!("insertvalue {ty} {a}, {word} 0, 1"));
                let c = self.reg(format!("insertvalue {ty} {b}, {word} {len}, 2"));
                return Ok(self.reg(format!("insertvalue {ty} {c}, {word} {cap}, 3")));
            }
            Builtin::VecIntoIterNext | Builtin::VecIntoIterNextBack | Builtin::Pop => {
                let Ty::Adt(_, elems) = out else {
                    bail!("expected Option output for vector extraction")
                };
                let elem_ty = self.ty(&elems[0]);
                // Pop is next_back on [0, len). Never form an element address
                // on the empty path. Commit ownership before returning Some.
                let pop = *op == Builtin::Pop;
                let (cur_ty, end_field) = if pop {
                    (self.ty(&Ty::string()), 1)
                } else {
                    (format!("{{ ptr, {word}, {word}, {word} }}"), 2)
                };
                let cur = self.reg(format!("load {cur_ty}, ptr {x}"));
                let data = self.reg(format!("extractvalue {cur_ty} {cur}, 0"));
                let start = if pop {
                    "0".to_owned()
                } else {
                    self.reg(format!("extractvalue {cur_ty} {cur}, 1"))
                };
                let end = self.reg(format!("extractvalue {cur_ty} {cur}, {end_field}"));
                let has = self.reg(format!("icmp ult {word} {start}, {end}"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {has}, label %vi_some{id}, label %vi_none{id}"
                ));
                self.line(format!("vi_some{id}:"));
                let idx = if *op == Builtin::VecIntoIterNext {
                    let next = self.reg(format!("add {word} {start}, 1"));
                    let p = self.reg(format!("getelementptr {cur_ty}, ptr {x}, i32 0, i32 1"));
                    self.line(format!("  store {word} {next}, ptr {p}"));
                    start
                } else {
                    let prev = self.reg(format!("sub {word} {end}, 1"));
                    let p = self.reg(format!(
                        "getelementptr {cur_ty}, ptr {x}, i32 0, i32 {end_field}"
                    ));
                    self.line(format!("  store {word} {prev}, ptr {p}"));
                    prev
                };
                let addr = self.reg(format!("getelementptr {elem_ty}, ptr {data}, {word} {idx}"));
                let item = self.reg(format!("load {elem_ty}, ptr {addr}"));
                let tagged = self.reg(format!("insertvalue {ty} zeroinitializer, i8 1, 0"));
                let some_val =
                    self.reg(format!("insertvalue {ty} {tagged}, {elem_ty} {item}, 2, 0"));
                self.line(format!("  br label %vi_done{id}"));
                self.line(format!("vi_none{id}:"));
                self.line(format!("  br label %vi_done{id}"));
                self.line(format!("vi_done{id}:"));
                return Ok(self.reg(format!(
                    "phi {ty} [ {some_val}, %vi_some{id} ], [ zeroinitializer, %vi_none{id} ]"
                )));
            }
            Builtin::VecIntoIterLen => {
                let cur_ty = &format!("{{ ptr, {word}, {word}, {word} }}");
                let cur = self.reg(format!("load {cur_ty}, ptr {x}"));
                let start = self.reg(format!("extractvalue {cur_ty} {cur}, 1"));
                let end = self.reg(format!("extractvalue {cur_ty} {cur}, 2"));
                return Ok(self.reg(format!("sub {word} {end}, {start}")));
            }
            Builtin::IntoCursor => {
                return Ok(self.reg(format!("insertvalue {ty} {x}, {word} 0, 2")));
            }
            Builtin::CursorNext => {
                // Commit the transfer before executing callbacks or user code.
                let buf = self.ty(&Ty::string());
                let data = self.reg(format!("load ptr, ptr {x}"));
                let cursor = self.reg(format!("getelementptr {buf}, ptr {x}, i32 0, i32 2"));
                let index = self.reg(format!("load {word}, ptr {cursor}"));
                let offset = self.reg(format!("getelementptr {ty}, ptr {data}, {word} {index}"));
                let next = self.reg(format!("add {word} {index}, 1"));
                self.line(format!("  store {word} {next}, ptr {cursor}"));
                return Ok(self.reg(format!("load {ty}, ptr {offset}")));
            }
            Builtin::Remove(swap) => {
                let index = self.load(body, args[1]);
                let view = self.reg(format!("load {}, ptr {x}", self.ty(&Ty::text())));
                let (data, len) = self.view(&view);
                let invalid = self.reg(format!("icmp uge {word} {index}, {len}"));
                self.guard(&invalid, span, "index out of bounds");
                let last = self.reg(format!("sub {word} {len}, 1"));
                let len_ptr = self.reg(format!(
                    "getelementptr {{ ptr, {word} }}, ptr {x}, i32 0, i32 1"
                ));
                self.line(format!("  store {word} {last}, ptr {len_ptr}"));
                let dst = self.reg(format!("getelementptr {ty}, ptr {data}, {word} {index}"));
                let value = self.reg(format!("load {ty}, ptr {dst}"));
                // No move for the last element. Distinct slots are disjoint
                // (or zero bytes), but shifting a suffix can overlap.
                let shift = self.reg(format!("icmp ne {word} {index}, {last}"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {shift}, label %move{id}, label %removed{id}"
                ));
                self.line(format!("move{id}:"));
                let stride = self.stride(out);
                if *swap {
                    let src = self.reg(format!("getelementptr {ty}, ptr {data}, {word} {last}"));
                    self.copy_bytes(&dst, &src, &stride);
                } else {
                    let src = self.reg(format!("getelementptr {ty}, ptr {dst}, i32 1"));
                    let count = self.reg(format!("sub {word} {last}, {index}"));
                    let bytes = self.reg(format!("mul {word} {count}, {stride}"));
                    self.move_bytes(&dst, &src, &bytes);
                }
                self.line(format!("  br label %removed{id}"));
                self.line(format!("removed{id}:"));
                return Ok(value);
            }
            _ => bail!("invalid allocation operation {op:?}"),
        }
        Ok("zeroinitializer".into())
    }
}
