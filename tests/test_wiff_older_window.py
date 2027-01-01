"""The scan window of the older `.wiff` method layout: first start to last stop, on streams with invented masses."""
import struct

from mzlab.reader import methodinfo


class Streams:
    def __init__(self, *ranges, size=72):
        self.streams = {}
        for k, (start, stop) in enumerate(ranges):
            d = bytearray(size)
            struct.pack_into("<2d", d, 36, start, stop)
            self.streams[f"x/MassRange{k}/MassRange"] = bytes(d)

    def read(self, name):
        return self.streams[name]


def test_window_from_first_start_to_last_stop():
    assert methodinfo._older_window(Streams((120.0, 310.0), (305.0, 1550.0)), "x/") == [120.0, 1550.0]


def test_offsets_and_other_layouts_give_no_window():
    assert methodinfo._older_window(Streams((0.0, 2.0), (1.0, 3.0)), "x/") is None
    assert methodinfo._older_window(Streams((400.0, 400.0)), "x/") is None
    assert methodinfo._older_window(Streams((120.0, 310.0), size=296), "x/") is None
    assert methodinfo._older_window(Streams(), "x/") is None
