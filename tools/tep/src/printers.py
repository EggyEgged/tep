"""GDB pretty printers for tep's native DWARF layouts.

Only read inferior memory. Lengths can be garbage before initialization or
after moves, so bound all traversals and let GDB report inaccessible memory.
"""
import gdb


class Text:
    def __init__(self, value):
        self.value = value

    def to_string(self):
        size = int(self.value['len'])
        if not size:
            return ''
        text = self.value['data'].string('utf-8', 'replace', min(size, 4096))
        return text + ('…' if size > 4096 else '')

    def display_hint(self):
        return 'string'


class Sequence:
    def __init__(self, value):
        self.value = value

    def to_string(self):
        return f"{self.value.type.tag} len={self.value['len']}"

    def children(self):
        for index in range(min(1024, int(self.value['len']))):
            yield f'[{index}]', self.value['data'][index]

    def display_hint(self):
        return 'array'


class Variant:
    def __init__(self, value):
        self.value = value
        index = int(value['__tag'])
        fields = value.type.fields()
        self.arm = fields[index + 1].name if 0 <= index < len(fields) - 1 else None

    def to_string(self):
        return self.arm or f"<invalid tag {self.value['__tag']}>"

    def children(self):
        if self.arm:
            payload = self.value[self.arm]
            for index, field in enumerate(payload.type.fields()):
                yield f'[{index}]', payload[field]

    def display_hint(self):
        return 'array'


class Map:
    def __init__(self, value):
        self.value = value

    def to_string(self):
        return f"HashMap len={self.value['size']}"

    def children(self):
        slots = self.value['slots']
        count = 0
        for index in range(min(4096, int(slots['len']))):
            if count >= int(self.value['size']):
                return
            slot = slots['data'][index]
            if int(slot['__tag']) == 1:
                item = slot['Occupied']
                yield f'[{2 * count}]', item['_1']
                yield f'[{2 * count + 1}]', item['_2']
                count += 1

    def display_hint(self):
        return 'map'


def tep_lookup(value):
    if value.type.code != gdb.TYPE_CODE_STRUCT:
        return None
    name = value.type.tag or ''
    fields = value.type.fields()
    if fields and fields[0].name == '__tag':
        return Variant(value)
    if fields and fields[0].name == 'data':
        if name in ('String', '&str', '&mut str'):
            return Text(value)
        if name.startswith(('Vec[', '&[', '&mut [')):
            return Sequence(value)
    if name.partition('[')[0].split('_')[-1] == 'HashMap' and fields and fields[0].name == 'slots':
        return Map(value)
    return None


def tep_on_stop(event):
    if isinstance(event, gdb.SignalEvent) and event.stop_signal == 'SIGABRT':
        gdb.write('Abort backtrace\n')
        gdb.execute('backtrace')


gdb.pretty_printers.insert(0, tep_lookup)
