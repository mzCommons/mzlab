"""More pairs of `programmati` (tools/wiff_riferimento.py), invented values: a window for each scheduled transition, and the real times of the acquisition."""
import struct


def own_windows(out, Writer, mrm_method, blocks, method):
    # the same run with a window for each transition: the flag and the default window in `sMRMEX`, the windows (s) in `MassRangeExEx`; the targets have
    # more than one decimal, the last transition has counts one cycle out of its window and its window opens after the end of the run
    own = [(364.5, 176.0, 0.5468, "s0", 40.0, 10.0, 25.0, 5.0), (364.5, 159.0, 1.5312, "s1", 41.0, 10.0, 35.0, 6.0), (250.25, 100.5, 9.25, "s2", 30.0, 9.0, 15.0, 4.0)]
    names = [t[3].encode("utf-16le") for t in own]
    entries = b"".join(struct.pack("<H", len(n)) + n + struct.pack("<dIdd", s, 1, 1.0, 1.0) for n, s in zip(names, (40.0, 130.0, 40.0)))
    method |= {"Experiment1/MassRangeEx/MassRangeEx": mrm_method(own), "Experiment1/sMRMEX": bytes(28) + struct.pack("<IIII", 30, 0, 1, 40),
               "Experiment1/MassRangeExEx/MassRangeExEx": bytes(32) + entries}
    w = Writer()
    w.sample(1, blocks, method)
    w.save(out, "programmati_finestre")
    # and with the times (ms) each transition was really acquired: the second one had less time than its window
    adw = "SampleSubtree/Sample1/SampleDAM/sMRMPro_adw2/sMRMPro_adw_"
    w.streams |= {adw + "Info": bytes(36) + struct.pack("<I", 3), adw + "Times": bytes(32) + struct.pack("<6I", 12000, 175000, 58000, 118000, 121000, 180000)}
    # the dwell (ms) that the acquisition computed for each transition
    w.streams["SampleSubtree/Sample1/SampleDAMEx/sMRM2/sMRM_CalcDwells"] = bytes(32) + struct.pack("<ddd", 4.25, 3.0, 12.3456789)
    w.save(out, "programmati_prolungati")
